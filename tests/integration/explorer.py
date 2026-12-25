"""Run an isolated, disposable explorer on loopback. No persistent accounts."""
import http.client
import json
import os
import secrets
import signal
import socket
import subprocess
import sys
import time
from contextlib import ExitStack
from datetime import datetime, timedelta, timezone

profile = sys.argv[1]
demo = profile == "demo"
api, web = (3018, 5188) if demo else (3019, 5189)
base = {k: v for k, v in os.environ.items() if k in (
    "HOME", "PATH", "LD_LIBRARY_PATH", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR",
    "PLAYWRIGHT_BROWSERS_PATH", "CI", "LANG", "TERM")}
server = "./target/debug/muninn-server"


def url(role):
    password = os.environ["MUNINN_" + role.upper()]
    return f"postgres://muninn_{role}:{password}@127.0.0.1:{os.environ['MUNINN_TEST_PORT']}/postgres"


def call(path, payload, token=None):
    headers = {"Content-Type": "application/json", "Idempotency-Key": secrets.token_hex(16)}
    if token:
        headers["Authorization"] = "Bearer " + token
    client = http.client.HTTPConnection("127.0.0.1", api, timeout=10)
    try:
        client.request("POST", "/api/v1/" + path, json.dumps(payload), headers)
        res = client.getresponse()
        if res.status not in (200, 201):
            raise RuntimeError(f"Fixture {path} failed with HTTP {res.status}")
        return json.load(res)
    finally:
        client.close()


def stop(child):
    if child.poll() is None:
        child.terminate()
        try:
            child.wait(timeout=5)
        except subprocess.TimeoutExpired:
            child.kill()
            child.wait()


def start(stack, cmd, port, env):
    child = subprocess.Popen(cmd, env=base | env)
    stack.callback(stop, child)
    for _ in range(150):
        if child.poll() is not None:
            break
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=1):
                return child
        except OSError:
            time.sleep(.1)
    raise RuntimeError("Service failed to start")


def seed():
    root = call("sessions", {"login": "root", "password": admin})["secret"]
    for user in ("demo", "other"):
        invite = call("enrollments", {"login": user, "may_create": True}, root)
        password = secrets.token_hex(12)
        call("enrollments/complete", {"code": invite["secret"], "password": password})
        token = call("sessions", {"login": user, "password": password})["secret"]
        name = "Northstar review" if user == "demo" else "Private fixture"
        op = call("operations", {"name": name}, token)["id"]
        if user == "demo":
            login = password
            entries = [
                ("review", "Reviewed access records for the design team"),
                ("note", "Recorded the scope of the quarterly review"),
                ("observation", "Matched the inventory against the equipment register"),
                ("review", "Verified the backup schedule with the service owner"),
                ("note", "Documented the remaining follow-up questions"),
            ]
            now = datetime.now(timezone.utc) - timedelta(hours=1)
            events = [{"event_type": kind, "summary": title,
                       "attributes": {"reference": f"NS-{i+100}"},
                       "occurred_at": (now - timedelta(minutes=i*9)).isoformat()}
                      for i, (kind, title) in enumerate(entries * 30)]
            call(f"operations/{op}/events:batch", {"schema_version": 1, "events": events}, token)
    return login


def interrupt(signum, _frame):
    raise SystemExit(128 + signum)


signal.signal(signal.SIGTERM, interrupt)
signal.signal(signal.SIGINT, interrupt)
with ExitStack() as stack:
    for port in (api, web):
        with socket.socket() as probe:
            probe.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            probe.bind(("127.0.0.1", port))
    admin = secrets.token_hex(24)
    subprocess.run([server, "bootstrap", "root"], input=admin, text=True, check=True,
                   env=base | {"MUNINN_MIGRATION_URL": url("migration")})
    backend = start(stack, [server], api, {"MUNINN_PORT": str(api),
                    "MUNINN_DATABASE_URL": url("runtime"), "MUNINN_WORKER_URL": url("worker")})
    password = seed()
    frontend = start(stack, ["node", "node_modules/vite/bin/vite.js", "apps/web",
                     "--host", "127.0.0.1", "--port", str(web), "--strictPort"], web,
                     {"MUNINN_PROFILE": profile})
    if demo:
        if not sys.stdout.isatty():
            raise RuntimeError("Run the demo in an interactive terminal")
        tty = sys.stdout
        print(f"Open http://127.0.0.1:{web}   Login demo   Password {password}", file=tty)
        print("Ctrl+C discards this workspace.", file=tty)
        while frontend.poll() is None and backend.poll() is None:
            time.sleep(1)
        raise RuntimeError("Demo service stopped unexpectedly")
    else:
        subprocess.run(["node", "node_modules/@playwright/test/cli.js", "test",
                        "--config", "tests/explorer.config.ts"], check=True,
                       env=base | {"FIXTURE_PASSWORD": password, "FIXTURE_ADMIN": admin})
