import { QueryClient, QueryClientProvider, useQuery, useQueryClient } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useRef, useState } from "react";
import { field, Form, message, type Api, type Schema } from "./common";
import { Detail } from "./Detail";

type Props = {
  api: Api;
  user: string;
  op: Schema["Operation"];
  update: (op: Schema["Operation"]) => void;
};
type Filters = Schema["Filters"];
const iso = (s: string) => (s ? new Date(s).toISOString() : undefined);
function local(value?: string | null) {
  if (!value) return "";
  const date = new Date(value);
  return new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
}
export function Explorer(props: Props) {
  const [cache] = useState(
    () =>
      new QueryClient({
        defaultOptions: { queries: { retry: false, gcTime: 0, refetchOnWindowFocus: true } },
      }),
  );
  const [scope] = useState(() => props.api.scope());
  useEffect(
    () => () => {
      scope.close();
      cache.clear();
    },
    [cache, scope],
  );
  return (
    <QueryClientProvider client={cache}>
      <Journal {...props} api={scope} />
    </QueryClientProvider>
  );
}

function useStream(api: Api, op: string, reset: () => void, watermark?: string) {
  const cache = useQueryClient();
  // Only a full resync may advance past changes we have not consumed.
  const [anchor, setAnchor] = useState<string>();
  useEffect(() => {
    if (!anchor && watermark) setAnchor(watermark);
  }, [anchor, watermark]);
  const [status, setStatus] = useState("Connecting");
  useEffect(() => {
    if (!anchor) return;
    const controller = new AbortController();
    let mark = anchor;
    let retry = 0,
      timer = 0;
    const keys = new Set<string>();
    function schedule(key: string) {
      keys.add(key);
      if (!timer)
        timer = window.setTimeout(() => {
          timer = 0;
          for (const key of keys) void cache.invalidateQueries({ queryKey: [key] });
          keys.clear();
        }, 200);
    }
    async function connect() {
      try {
        await api.subscribe(
          op,
          mark,
          controller.signal,
          () => setStatus("Live"),
          (id, item) => {
            mark = id;
            if (item.kind === "annotation" || item.kind === "correction") schedule("revisions");
            else schedule("timeline");
          },
        );
        if (!controller.signal.aborted) {
          setStatus("Syncing");
          const snapshot = await api.call("timeline", { path: { op }, query: { limit: 1 } });
          if (controller.signal.aborted) return;
          mark = snapshot.watermark;
          reset();
          await cache.invalidateQueries();
        }
      } catch {
        if (!controller.signal.aborted) setStatus("Disconnected · retrying");
      }
      if (!controller.signal.aborted) retry = window.setTimeout(connect, 2000);
    }
    void connect();
    return () => {
      controller.abort();
      clearTimeout(retry);
      clearTimeout(timer);
    };
  }, [api, op, anchor, cache]);
  return status;
}

function Journal({ api, user, op, update }: Props) {
  const path = { op: op.id };
  const [tab, setTab] = useState("Timeline");
  const [filters, setFilters] = useState<Filters>({});
  const [pages, setPages] = useState<string[]>([]);
  const [id, select] = useState("");
  const [save, setSave] = useState(false);
  const [detail, setDetail] = useState(false);
  const table = useRef<HTMLDivElement>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const access = useQuery({
    queryKey: ["access"],
    queryFn: () => api.call("detail", { path }),
    refetchInterval: 15000,
  });
  useEffect(() => {
    if (access.data && (access.data.role !== op.role || access.data.archived !== op.archived))
      update(access.data);
  }, [access.data, op, update]);
  const canWrite = !op.archived && ["manager", "contributor"].includes(op.role);
  const cursor = pages.at(-1);
  const timeline = useQuery({
    queryKey: ["timeline", filters, cursor],
    queryFn: () =>
      api.call("timeline", {
        path,
        query: {
          event_type: filters.event_type ?? undefined,
          source_id: filters.source_id ?? undefined,
          from: filters.from ?? undefined,
          until: filters.until ?? undefined,
          oldest_first: filters.oldest_first,
          limit: 100,
          cursor,
        },
      }),
  });
  const status = useStream(api, op.id, () => setPages([]), timeline.data?.watermark);
  const rows = timeline.data?.items ?? [];
  const selected = id || rows[0]?.id;
  const virtual = useVirtualizer({
    count: rows.length,
    getScrollElement: () => table.current,
    estimateSize: () => 64,
    overscan: 4,
  });
  function navigate(next: string[], filter = filters) {
    setPages(next);
    setFilters(filter);
    select("");
    setDetail(false);
    setTab("Timeline");
    setSave(false);
    table.current?.scrollTo(0, 0);
  }
  function open(target: string) {
    select(target);
    setDetail(true);
    requestAnimationFrame(() => heading.current?.focus());
  }
  function back() {
    setDetail(false);
    requestAnimationFrame(() => table.current?.focus());
  }
  const asc = !!filters.oldest_first;
  return (
    <>
      <div className="row toolbar">
        <span className={"live " + (status === "Live" ? "on" : "")} role="status">
          {status}
        </span>
        <span className="kicker">
          {op.role}
          {op.archived ? " · Archived" : ""}
        </span>
        {canWrite && (
          <button className="primary push" onClick={() => setTab("New event")}>
            + New event
          </button>
        )}
      </div>
      <nav>
        {["Timeline", "Saved views", ...(op.role === "manager" ? ["Manage"] : [])].map((t) => (
          <button
            key={t}
            aria-current={tab === t ? "page" : undefined}
            onClick={() => {
              setTab(t);
              setDetail(false);
            }}
          >
            {t}
          </button>
        ))}
      </nav>
      {tab === "New event" && canWrite && (
        <Entry
          api={api}
          op={op.id}
          saved={(target) => {
            navigate([], {});
            void timeline.refetch();
            open(target);
          }}
        />
      )}
      {tab === "Manage" && op.role === "manager" && <Manage api={api} op={op} update={update} />}
      {tab === "Saved views" && <Views api={api} op={op} apply={(f) => navigate([], f)} />}
      <div hidden={tab !== "Timeline"} className={detail ? "reading" : ""}>
        <section className="filters" aria-label="Timeline filters">
          <Form
            key={JSON.stringify(filters)}
            label="Apply"
            submit={async (data) => {
              navigate([], {
                oldest_first: asc,
                event_type: field(data, "type") || undefined,
                source_id: field(data, "source") || undefined,
                from: iso(field(data, "from")),
                until: iso(field(data, "until")),
              });
            }}
          >
            <label>
              Type
              <input name="type" defaultValue={filters.event_type ?? ""} placeholder="All types" />
            </label>
            <label>
              Source
              <input name="source" defaultValue={filters.source_id ?? ""} placeholder="Source ID" />
            </label>
            <label>
              From
              <input name="from" type="datetime-local" defaultValue={local(filters.from)} />
            </label>
            <label>
              Until
              <input name="until" type="datetime-local" defaultValue={local(filters.until)} />
            </label>
          </Form>
          <button onClick={() => navigate([], {})}>Clear</button>
          {!op.archived && <button onClick={() => setSave(!save)}>Save view</button>}
        </section>
        {save && !op.archived && (
          <Form
            label="Save"
            submit={async (data) => {
              await api.call("save", { path, body: { name: field(data, "name"), filters } });
              setSave(false);
              setTab("Saved views");
            }}
          >
            <label>
              View name
              <input name="name" required />
            </label>
          </Form>
        )}
        <div className="spread">
          <section className="timeline">
            <div className="columns labels">
              <button onClick={() => navigate([], { ...filters, oldest_first: !asc })}>
                Time {asc ? "↑" : "↓"}
              </button>
              <span>Type</span>
              <span>Summary</span>
            </div>
            {timeline.isPending ? (
              <p role="status">Loading events…</p>
            ) : timeline.error ? (
              <p role="alert">
                {message(timeline.error)} <button onClick={() => void timeline.refetch()}>Retry</button>
              </p>
            ) : !rows.length ? (
              <p>No events match this view.</p>
            ) : (
              <div
                className="scroll"
                ref={table}
                tabIndex={0}
                role="listbox"
                aria-label="Events"
                aria-activedescendant={
                  virtual.getVirtualItems().some((r) => rows[r.index]?.id === selected)
                    ? "row-" + selected
                    : undefined
                }
                onKeyDown={(e) => {
                  const index = rows.findIndex((r) => r.id === selected);
                  const next = (
                    {
                      ArrowDown: index + 1,
                      ArrowUp: index - 1,
                      Home: 0,
                      End: rows.length - 1,
                    } as Record<string, number>
                  )[e.key];
                  if (e.key === "Enter" && selected) {
                    e.preventDefault();
                    open(selected);
                  }
                  if (next !== undefined) {
                    e.preventDefault();
                    const n = Math.min(rows.length - 1, Math.max(0, next));
                    select(rows[n].id);
                    virtual.scrollToIndex(n);
                  }
                }}
              >
                <div style={{ height: virtual.getTotalSize(), position: "relative" }}>
                  {virtual.getVirtualItems().map((item) => {
                    const row = rows[item.index];
                    return (
                      <div
                        key={row.id}
                        id={"row-" + row.id}
                        role="option"
                        className="columns record"
                        aria-selected={selected === row.id}
                        aria-posinset={item.index + 1}
                        aria-setsize={rows.length}
                        style={{ transform: "translateY(" + item.start + "px)" }}
                        onClick={() => open(row.id)}
                      >
                        <time dateTime={row.occurred_at}>
                          {new Date(row.occurred_at).toLocaleString(undefined, {
                            month: "short",
                            day: "numeric",
                            hour: "2-digit",
                            minute: "2-digit",
                            hour12: false,
                          })}
                        </time>
                        <span>{row.event_type}</span>
                        <strong>{row.summary}</strong>
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
            <footer className="row">
              <button disabled={!pages.length} onClick={() => navigate(pages.slice(0, -1))}>
                Previous
              </button>
              <span>Page {pages.length + 1}</span>
              <button
                disabled={!timeline.data?.next_cursor}
                onClick={() => navigate([...pages, timeline.data?.next_cursor ?? ""])}
              >
                {asc ? "Later" : "Earlier"} events
              </button>
            </footer>
          </section>
          <aside
            aria-label="Selected event"
            onKeyDown={(e) => {
              if (e.key === "Escape") back();
            }}
          >
            <button className="link" onClick={back}>
              ← Back to list
            </button>
            <h2 ref={heading} tabIndex={-1}>
              Selected event
            </h2>
            {selected ? (
              <Detail
                key={selected}
                pin={() => select(selected)}
                api={api}
                op={op.id}
                id={selected}
                canWrite={canWrite}
                user={user}
              />
            ) : (
              <p>Select an event to inspect its original record.</p>
            )}
          </aside>
        </div>
      </div>
    </>
  );
}

function Entry({ api, op, saved }: { api: Api; op: string; saved: (id: string) => void }) {
  const attempt = useRef({ body: "", key: "" });
  return (
    <section className="panel">
      <h2>New event</h2>
      <Form
        label="Record event"
        submit={async (data) => {
          const body = {
            schema_version: 1,
            events: [
              {
                event_type: field(data, "type"),
                occurred_at: iso(field(data, "time"))!,
                summary: field(data, "summary"),
              },
            ],
          };
          const text = JSON.stringify(body);
          if (attempt.current.body !== text) attempt.current = { body: text, key: crypto.randomUUID() };
          const result = await api.call("ingest", {
            path: { op },
            header: { "Idempotency-Key": attempt.current.key },
            body,
          });
          saved(result.items[0].event_id);
        }}
      >
        <label>
          Event type
          <input name="type" defaultValue="note" required />
        </label>
        <label>
          Local time
          <input
            name="time"
            type="datetime-local"
            defaultValue={local(new Date().toISOString())}
            required
          />
        </label>
        <label>
          Summary
          <textarea name="summary" required />
        </label>
      </Form>
    </section>
  );
}

function Views({ api, op, apply }: { api: Api; op: Props["op"]; apply: (f: Filters) => void }) {
  const [after, setAfter] = useState<string>();
  const list = useQuery({
    queryKey: ["views", after],
    queryFn: () => api.call("views", { path: { op: op.id }, query: { after } }),
  });
  return (
    <section className="panel">
      <h2>Saved views</h2>
      {list.isPending ? (
        "Loading views…"
      ) : list.error ? (
        <p role="alert">{message(list.error)}</p>
      ) : !list.data?.length ? (
        "No saved views."
      ) : (
        list.data.map((view) => (
          <div className="row" key={view.id}>
            <button onClick={() => apply(view.filters)}>{view.name}</button>
            {!op.archived && (
              <Form
                label="Delete view"
                submit={async () => {
                  await api.call("remove_view", {
                    path: { op: op.id, target: view.id },
                    body: { expected_version: view.version },
                  });
                  void list.refetch();
                }}
              >
                {null}
              </Form>
            )}
          </div>
        ))
      )}
      {after && <button onClick={() => setAfter(undefined)}>First page</button>}
      {list.data?.length === 50 && (
        <button onClick={() => setAfter(list.data?.at(-1)?.id)}>More views</button>
      )}
    </section>
  );
}

function Manage({ api, op, update }: Pick<Props, "api" | "op" | "update">) {
  const path = { op: op.id };
  const [after, setAfter] = useState<string>();
  const members = useQuery({
    queryKey: ["members", after],
    queryFn: () => api.call("members", { path, query: { after } }),
  });
  const cache = useQueryClient();
  async function refresh() {
    const fresh = await api.call("detail", { path });
    cache.setQueryData(["access"], fresh);
    update(fresh);
    void members.refetch();
  }
  return (
    <section className="panel">
      <h2>Manage {op.name}</h2>
      <Form
        label={op.archived ? "Reopen operation" : "Archive operation"}
        submit={async () => {
          await api.call(op.archived ? "reopen" : "archive", { path });
          await refresh();
        }}
      >
        {null}
      </Form>
      <h3>Members</h3>
      {!op.archived && (
        <Form
          label="Set membership"
          done="Membership saved"
          submit={async (data) => {
            await api.call("assign", {
              path: { ...path, target: field(data, "id") },
              body: { role: field(data, "role") },
            });
            await refresh();
          }}
        >
          <label>
            Account ID
            <input name="id" required />
          </label>
          <label>
            Role
            <select name="role">
              <option>viewer</option>
              <option>contributor</option>
              <option>manager</option>
            </select>
          </label>
        </Form>
      )}
      {members.isPending ? (
        "Loading members…"
      ) : members.error ? (
        <p role="alert">{message(members.error)}</p>
      ) : (
        members.data?.map((m) => (
          <div className="row" key={m.id}>
            <code>{m.id}</code>
            {m.role}
            {
              <Form
                label="Remove"
                submit={async () => {
                  await api.call("remove", { path: { ...path, target: m.id } });
                  await refresh();
                }}
              >
                {null}
              </Form>
            }
          </div>
        ))
      )}
      {after && <button onClick={() => setAfter(undefined)}>First page</button>}
      {members.data?.length === 50 && (
        <button onClick={() => setAfter(members.data?.at(-1)?.id)}>More members</button>
      )}
    </section>
  );
}
