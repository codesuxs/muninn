import { useEffect, useState } from "react";
import { Brand, client, field, Form, message, type Api, type Schema } from "./common";
import { Explorer } from "./Explorer";

type User = { api: Api; session: Schema["Session"] };
export function App() {
  const [user, setUser] = useState<User>();
  const [notice, setNotice] = useState("");
  const [mode, setMode] = useState("Sign in");
  const [revision, setRevision] = useState(0);
  useEffect(() => () => user?.api.close(), [user]);
  if (user)
    return (
      <Workspace
        key={revision}
        {...user}
        notice={notice}
        logout={() => {
          setUser(undefined);
          setNotice("");
          void user.api
            .logout()
            .catch(() => setNotice("Signed out locally. Server logout could not be confirmed."));
        }}
      />
    );
  return (
    <main className="welcome">
      <section className="identity">
        <Brand />
        <p>Operation journal</p>
        <svg className="landscape" aria-hidden="true" viewBox="0 0 600 340">
          {Array.from({ length: 33 }, (_, i) => (
            <path
              key={i}
              d={`M-10 ${130 + i * 7} Q120 ${30 + i * 9} 240 ${140 + i * 6} T610 ${55 + i * 8}`}
            />
          ))}
        </svg>
      </section>
      <section className="auth">
        <span className="kicker">Local workspace</span>
        <h2>{mode}</h2>
        {notice && <p role="status">{notice}</p>}
        <Form
          key={mode}
          label={mode}
          submit={async (data) => {
            const password = field(data, "password");
            if (mode !== "Sign in") {
              await client().call(mode === "Enroll" ? "enroll" : "recover", {
                body: { code: field(data, "code"), password },
              });
              setNotice("Password saved. Sign in with your account.");
              setMode("Sign in");
              return;
            }
            const { secret } = await client().call("login", {
              body: { login: field(data, "login"), password },
            });
            const api = client(
              secret,
              () => {
                setUser(undefined);
                setNotice("Session expired. Sign in again.");
              },
              () => {
                setRevision((v) => v + 1);
                setNotice("Access changed. Choose an available operation.");
              },
            );
            const session = await api.call("session", {});
            setNotice("");
            setUser({ api, session });
          }}
        >
          {mode === "Sign in" ? (
            <label>
              Login
              <input name="login" autoComplete="username" required />
            </label>
          ) : (
            <label>
              One-time code
              <input name="code" type="password" autoComplete="off" required />
            </label>
          )}
          <label>
            {mode === "Sign in" ? "Password" : "New password (15+ characters)"}
            <input
              name="password"
              type="password"
              minLength={15}
              autoComplete={mode === "Sign in" ? "current-password" : "new-password"}
              required
            />
          </label>
        </Form>
        <div className="row">
          {["Sign in", "Enroll", "Reset password"]
            .filter((option) => option !== mode)
            .map((option) => (
              <button
                className="link"
                key={option}
                onClick={() => {
                  setNotice("");
                  setMode(option);
                }}
              >
                {option}
              </button>
            ))}
        </div>
      </section>
    </main>
  );
}

function Workspace({ api, session, notice, logout }: User & { notice: string; logout: () => void }) {
  const [list, setList] = useState<Schema["Operation"][]>([]);
  const [selected, select] = useState("");
  const [more, setMore] = useState<string>();
  const [page, show] = useState("Timeline");
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const [invite, setInvite] = useState("");
  const [reload, setReload] = useState(0);
  useEffect(() => {
    let active = true;
    setLoading(true);
    api
      .call("list", {})
      .then((rows) => {
        if (!active) return;
        setList(rows);
        setMore(rows.length === 50 ? rows.at(-1)?.id : undefined);
        setError("");
        select(rows[0]?.id ?? "");
      })
      .catch((e) => {
        if (active) setError(message(e));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [api, reload]);
  useEffect(() => {
    if (!selected || page !== "Account") return;
    const scoped = api.scope();
    const validate = () => {
      void scoped.call("detail", { path: { op: selected } }).catch(() => {});
    };
    validate();
    const timer = setInterval(validate, 15000);
    window.addEventListener("focus", validate);
    return () => {
      scoped.close();
      clearInterval(timer);
      window.removeEventListener("focus", validate);
    };
  }, [api, selected, page]);
  const current = list.find((o) => o.id === selected);
  return (
    <>
      <header>
        <Brand />
        {list.length > 0 && (
          <select
            aria-label="Operation"
            value={selected}
            onChange={(e) => {
              select(e.target.value);
              show("Timeline");
            }}
          >
            {list.map((o) => (
              <option key={o.id} value={o.id}>
                {o.name}
                {o.archived ? " · Archived" : ""}
              </option>
            ))}
          </select>
        )}
        {more && (
          <button
            onClick={async () => {
              try {
                const rows = await api.call("list", { query: { after: more } });
                setList((old) => [...old, ...rows.filter((r) => !old.some((o) => o.id === r.id))]);
                setMore(rows.length === 50 ? rows.at(-1)?.id : undefined);
              } catch (e) {
                setError(message(e));
              }
            }}
          >
            More operations
          </button>
        )}
        <button className="account" onClick={() => show(page === "Account" ? "Timeline" : "Account")}>
          Account
        </button>
        <button onClick={logout}>Sign out</button>
      </header>
      <main>
        {notice && <p role="status">{notice}</p>}
        {error && (
          <p role="alert">
            {error} <button onClick={() => setReload((n) => n + 1)}>Retry</button>
          </p>
        )}
        {loading ? (
          <p role="status">Loading operations…</p>
        ) : page === "Account" || !current ? (
          <section className="panel">
            <h2>{current ? "Account" : "No operations yet"}</h2>
            <p>
              Your account ID <code>{session.id}</code>
            </p>
            <button
              onClick={() => {
                setReload((n) => n + 1);
                show("Timeline");
              }}
            >
              Refresh operations
            </button>
            {session.may_create && (
              <Form
                label="Create operation"
                submit={async (data) => {
                  const op = await api.call("create", { body: { name: field(data, "name") } });
                  setList([...list, op]);
                  select(op.id);
                  show("Timeline");
                }}
              >
                <label>
                  Operation name
                  <input name="name" required maxLength={128} />
                </label>
              </Form>
            )}
            {session.administrator && (
              <>
                <h3>Enrollment</h3>
                <Form
                  label="Issue code"
                  submit={async (data) => {
                    setInvite(
                      (
                        await api.call("invite", {
                          body: { login: field(data, "login"), may_create: data.has("create") },
                        })
                      ).secret,
                    );
                  }}
                >
                  <label>
                    New login
                    <input name="login" required />
                  </label>
                  <label>
                    <input type="checkbox" name="create" /> Can create operations
                  </label>
                </Form>
                {invite && (
                  <p>
                    Share privately within 15 minutes. <code>{invite}</code>{" "}
                    <button onClick={() => setInvite("")}>Hide</button>
                  </p>
                )}
              </>
            )}
          </section>
        ) : (
          <Explorer
            key={current.id}
            api={api}
            user={session.id}
            op={current}
            update={(value) => setList((rows) => rows.map((o) => (o.id === value.id ? value : o)))}
          />
        )}
      </main>
    </>
  );
}
