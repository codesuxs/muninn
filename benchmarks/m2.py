"""Run only via just benchmark against its disposable local cluster."""
from concurrent.futures import ThreadPoolExecutor
from http.client import HTTPConnection
from pathlib import Path
from time import monotonic, sleep
import json
import math
import os
import resource
import secrets
import socket
import subprocess
import sys
import tempfile
import threading

DB = sys.argv[1]
SERVER = "target/release/muninn-server"
WORKER = "target/release/muninn-worker"
CLIENTS, REQUESTS, SIZE = 4, 32, 50
PASS = secrets.token_hex(24)
processes = []


def sql(query):
    return subprocess.check_output(
        ["docker", "exec", "-i", DB, "psql", "-XAtq", "-U", "postgres", "-v", "ON_ERROR_STOP=1"],
        input=query, text=True, timeout=15).strip()


def config(role):
    name = "muninn_" + role
    password = os.environ[name.upper()]
    port = os.environ["MUNINN_TEST_PORT"]
    return f"postgres://{name}:{password}@127.0.0.1:{port}/postgres?sslmode=disable"


def request(path, payload=None, token=None, key=None, expected=200):
    connection = HTTPConnection("127.0.0.1", 3000, timeout=15)
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    if key:
        headers["Idempotency-Key"] = key
    try:
        connection.request("POST" if payload is not None else "GET", path,
                           None if payload is None else json.dumps(payload), headers)
        response = connection.getresponse()
        data = response.read(65536)
        if response.status != expected:
            raise RuntimeError(f"unexpected HTTP {response.status}")
        return json.loads(data) if data else None
    finally:
        connection.close()


def start(binary, embedded=False):
    env = {"PATH": os.environ["PATH"]}
    if binary == SERVER:
        with socket.socket() as sock:
            if sock.connect_ex(("127.0.0.1", 3000)) == 0:
                raise RuntimeError("local test port 3000 is already occupied")
        env["MUNINN_DATABASE_URL"] = config("runtime")
    if embedded or binary == WORKER:
        env["MUNINN_WORKER_URL"] = config("worker")
    child = subprocess.Popen([binary], env=env)
    processes.append(child)
    if binary == SERVER:
        for _ in range(100):
            if child.poll() is not None:
                raise RuntimeError("server exited")
            try:
                request("/health/ready", expected=204)
                return child
            except ConnectionRefusedError:
                sleep(.05)
        raise RuntimeError("server readiness timeout")
    return child


def kill(process):
    if process.poll() is not None:
        raise RuntimeError("process exited unexpectedly")
    process.kill()
    process.wait(timeout=10)


def percentiles(values):
    ordered = sorted(values)
    return {f"p{p}": round(ordered[math.ceil(len(values)*p/100)-1], 3) for p in [50, 95, 99]}


def drain():
    started = monotonic()
    while monotonic()-started < 180:
        if sql("SELECT sum(pending) FROM core.counters") == "0":
            if sql("SELECT bool_and(projected=checkpoint) FROM core.counters") != "t":
                raise RuntimeError("checkpoint gap")
            return round(monotonic()-started, 3)
        sleep(.1)
    raise RuntimeError("worker drain timeout")


def monitor():
    # Live transaction observes only the disposable runtime's counter waits.
    proc = subprocess.Popen(["docker","exec","-i",DB,"psql","-XAtq","-U","postgres","-v","ON_ERROR_STOP=1"],
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    proc.stdin.write("""SELECT 'ready';
        DO $$ DECLARE waited integer=0; sample integer; BEGIN
          FOR i IN 1..200 LOOP
            PERFORM pg_stat_clear_snapshot();
            SELECT count(*) INTO sample FROM pg_stat_activity
              WHERE usename='muninn_runtime' AND wait_event_type='Lock' AND query LIKE '%core.counters%';
            waited=waited+sample;
            PERFORM pg_sleep(0.005);
          END LOOP;
          PERFORM set_config('bench.waited',waited::text,false);
        END $$;
        SELECT current_setting('bench.waited');
        """)
    proc.stdin.close()
    if proc.stdout.readline().strip() != "ready":
        raise RuntimeError("sampler startup failed")
    return proc


def crash_after_claim():
    # Block the disposable projection table so a committed lease is observable.
    blocker = subprocess.Popen(["docker","exec","-i",DB,"psql","-XAtq","-U","postgres","-v","ON_ERROR_STOP=1"],
                               stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    try:
        blocker.stdin.write("BEGIN; LOCK core.projected_changes IN ACCESS EXCLUSIVE MODE; SELECT 'locked';\n")
        blocker.stdin.flush()
        if blocker.stdout.readline().strip() != "locked":
            raise RuntimeError("projection lock failed")
        child = start(WORKER)
        for _ in range(30):
            if sql("SELECT count(*) FROM core.jobs WHERE state='leased'") == "1":
                kill(child)
                return
        raise RuntimeError("no lease observed before kill")
    finally:
        blocker.stdin.close()
        blocker.wait(timeout=10)


def run():
    subprocess.run([SERVER, "bootstrap", "operator"], input=PASS, text=True, check=True,
                   env={"MUNINN_MIGRATION_URL": config("migration")})
    server = start(SERVER)
    base = "/api/v1/"
    admin = request(base+"sessions", {"login":"operator", "password":PASS})["secret"]
    invitation = request(base+"enrollments", {"login":"writer", "may_create":True}, admin)
    request(base+"enrollments/complete", {"code":invitation["secret"], "password":PASS})
    user = request(base+"sessions", {"login":"writer", "password":PASS})["secret"]
    paths = [base+"operations/"+request(base+"operations", {"name":f"fixture-{i}"}, user)["id"]+"/events:batch"
             for i in range(CLIENTS)]
    result = dict(clients=CLIENTS, batch_size=SIZE, batches_per_run=REQUESTS,
                  cpu=next(line.split(":")[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                           if line.startswith("model name")), logical_cpus=os.cpu_count(),
                  memory_kib=os.sysconf("SC_PHYS_PAGES")*os.sysconf("SC_PAGE_SIZE")//1024,
                  storage="Disposable Docker volume on virtual disk",
                  postgres=sql("SHOW server_version"), fsync=sql("SHOW fsync"),
                  synchronous_commit=sql("SHOW synchronous_commit"), shared_buffers=sql("SHOW shared_buffers"))
    if result["fsync"] != "on" or result["synchronous_commit"] != "on":
        raise RuntimeError("invalid durability profile")
    event = {"event_type":"benchmark", "summary":"x"*900, "occurred_at":"2026-12-25T00:00:00Z"}
    result["batch_bytes"] = len(json.dumps({"schema_version":1,"events":[event]*SIZE}))
    with tempfile.TemporaryFile(mode="w+") as ledger:
        lock = threading.Lock()
        def load(scenario, count, spread):
            def submit(index):
                op = index % spread
                started = monotonic()
                data = request(paths[op], {"schema_version":1, "events":[event]*SIZE}, user,
                               f"{scenario}-{index}", 201)
                elapsed = (monotonic()-started)*1000
                if len(data["items"]) != SIZE or any(r["duplicate"] for r in data["items"]):
                    raise RuntimeError("invalid submission outcome")
                with lock:
                    for item in data["items"]:
                        ledger.write(paths[op].split("/")[4]+"|"+item["event_id"]+"\n")
                    ledger.flush()
                    os.fsync(ledger.fileno())
                return round(elapsed,3)
            sampler = monitor()
            start_time = monotonic()
            with ThreadPoolExecutor(max_workers=CLIENTS) as executor:
                samples = list(executor.map(submit, range(count)))
            elapsed = monotonic()-start_time
            if sampler.wait(timeout=10):
                raise RuntimeError("sampler failed")
            result[scenario] = dict(counter_lock_wait_samples=int(sampler.stdout.read()),request_ms=samples, latency_ms=percentiles(samples),
                                    events_per_second=round(count*SIZE/elapsed,2), failures=0)
        load("warmup", CLIENTS, CLIENTS)
        load("hot", REQUESTS, 1)
        load("distributed", REQUESTS, CLIENTS)
        result["outage_backlog"] = int(sql("SELECT sum(pending) FROM core.counters"))
        kill(server)
        server = start(SERVER)
        ledger.seek(0)
        acknowledged = ledger.read().splitlines()
        persisted = sql("SELECT operation_id,event_id FROM core.events").splitlines()
        if len(set(acknowledged)) != len(acknowledged) or sorted(acknowledged) != sorted(persisted):
            raise RuntimeError("acknowledgement ledger mismatch")
        result["acknowledged_before_kill"] = len(acknowledged)
        result["lost_after_restart"] = 0
        crash_after_claim()
        worker = start(WORKER)
        result["separate_drain_seconds"] = drain()
        result["expired_then_completed"] = int(sql("""SELECT count(*) FROM core.attempts a
            JOIN core.attempts b USING(operation_id,checkpoint,cycle)
            WHERE a.outcome='expired' AND b.outcome='done' AND b.attempt>a.attempt"""))
        if result["expired_then_completed"] != 1:
            raise RuntimeError("missing worker crash recovery")
        kill(worker)
        kill(server)
        server = start(SERVER, embedded=True)
        load("embedded", REQUESTS, CLIENTS)
        result["embedded_tail_seconds"] = drain()
        result["projection_lag_ms"] = json.loads(sql("""SELECT to_json(percentile_cont(ARRAY[0.50,0.95,0.99])
            WITHIN GROUP(ORDER BY extract(epoch FROM p.projected_at-c.recorded_at)*1000))
            FROM core.projected_changes p JOIN core.changes c USING(operation_id,checkpoint)"""))
        result["table_bytes"] = json.loads(sql("""SELECT json_object_agg(relname,pg_total_relation_size(oid))
            FROM pg_class WHERE relnamespace='core'::regnamespace AND relname IN ('events','jobs','changes','audit','retries')"""))
        result["wal_bytes"] = int(sql("SELECT wal_bytes FROM pg_stat_wal"))
        result["projected"] = int(sql("SELECT count(*) FROM core.projected_changes"))
        if result["projected"] != len(acknowledged)+REQUESTS*SIZE:
            raise RuntimeError("missing projections")
        kill(server)
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    result.update(child_cpu_seconds=round(usage.ru_stime+usage.ru_utime,3), max_child_rss_kib=usage.ru_maxrss)
    print(json.dumps(result,indent=2))


if __name__ == "__main__":
    try:
        run()
    finally:
        for child in processes:
            if child.poll() is None:
                kill(child)
