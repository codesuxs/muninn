import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Failure, field, Form, message, uuid7, type Api, type Schema } from "./common";

type Props = { api: Api; op: string; id: string; canWrite: boolean; user: string };
type Snapshot = Schema["Snapshot"];
type Edit = { correct: boolean; original?: Snapshot; id: string };

export function Detail(props: Props & { pin: () => void }) {
  const { api, op, id, canWrite } = props;
  const event = useQuery({
    queryKey: ["detail", id],
    queryFn: () => api.call("event", { path: { op, target: id } }),
  });
  const [conflict, setConflict] = useState<Snapshot>();
  const [edit, setEdit] = useState<Edit>();
  const cache = useQueryClient();
  const data = event.data;
  if (
    event.error &&
    (!data || (event.error instanceof Failure && [401, 403].includes(event.error.status)))
  )
    return (
      <p role="alert">
        {message(event.error)} <button onClick={() => void event.refetch()}>Retry</button>
      </p>
    );
  if (!data) return <p role="status">Loading event…</p>;
  function begin(correct: boolean, original?: Snapshot) {
    props.pin();
    setConflict(undefined);
    setEdit({ correct, original, id: original?.id ?? uuid7() });
  }
  return (
    <>
      {event.error && (
        <p role="alert">
          Refresh failed. Showing the last loaded event.{" "}
          <button onClick={() => void event.refetch()}>Retry</button>
        </p>
      )}
      <p className="kicker">{data.event_type} · Original</p>
      <p className="summary">{data.summary}</p>
      <time>{new Date(data.occurred_at).toLocaleString()}</time>
      <details>
        <summary>Attributes and source</summary>
        <dl>
          {Object.entries({ ...data, attributes: undefined, summary: undefined }).map(
            ([key, value]) =>
              value != null && (
                <div key={key}>
                  <dt>{key}</dt>
                  <dd>{String(value)}</dd>
                </div>
              ),
          )}
        </dl>
        <dl>
          {Object.entries(data.attributes).map(([key, value]) => (
            <div key={key}>
              <dt>{key}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      </details>
      {canWrite &&
        (!edit ? (
          <div className="row">
            <button onClick={() => begin(false)}>Add note</button>
            <button onClick={() => begin(true)}>Correct</button>
          </div>
        ) : (
          <section className="edit">
            <Form
              label={edit.correct ? "Save correction" : "Save note"}
              submit={async (values) => {
                const body = field(values, "body"),
                  reason = field(values, "reason");
                try {
                  if (edit.original) {
                    const path = { op, target: edit.id };
                    const expected_version = edit.original.version;
                    if (edit.correct)
                      await api.call("edit_correction", {
                        path,
                        body: { content: body, reason, expected_version },
                      });
                    else await api.call("edit_note", { path, body: { body, expected_version } });
                  } else {
                    const path = { op, target: id };
                    if (edit.correct)
                      await api.call("add_correction", {
                        path,
                        body: { id: edit.id, content: body, reason },
                      });
                    else await api.call("add_note", { path, body: { id: edit.id, body } });
                  }
                  setEdit(undefined);
                } catch (e) {
                  if (e instanceof Failure && e.status === 409 && edit.original) {
                    setConflict(
                      await api.call(edit.correct ? "correction" : "note", {
                        path: { op, target: edit.id },
                      }),
                    );
                  }
                  throw e;
                } finally {
                  void cache.invalidateQueries({ queryKey: ["revisions", id] });
                }
              }}
            >
              <label>
                {edit.correct ? "Correction" : "Annotation"}
                <textarea
                  autoFocus
                  name="body"
                  maxLength={16384}
                  required
                  defaultValue={edit.original?.body}
                />
              </label>
              {edit.correct && (
                <label>
                  Reason
                  <input name="reason" required defaultValue={edit.original?.reason ?? ""} />
                </label>
              )}
            </Form>
            {conflict && (
              <div>
                <p>Latest version {conflict.version}</p>
                <p>{conflict.body}</p>
                <p>{conflict.reason}</p>
                <button
                  onClick={() => {
                    setEdit({ ...edit, original: conflict });
                    setConflict(undefined);
                  }}
                >
                  Keep draft and edit version {conflict.version}
                </button>
              </div>
            )}
            <button onClick={() => setEdit(undefined)}>Cancel</button>
          </section>
        ))}
      {[false, true].map((correct) => (
        <Streams
          key={String(correct)}
          {...props}
          canWrite={canWrite && !edit}
          correct={correct}
          begin={begin}
        />
      ))}
    </>
  );
}

function Streams({
  api,
  op,
  id,
  user,
  canWrite,
  correct,
  begin,
}: Props & { correct: boolean; begin: (c: boolean, row: Snapshot) => void }) {
  const [after, setAfter] = useState<string>();
  const [history, setHistory] = useState("");
  const rows = useQuery({
    queryKey: ["revisions", id, correct, after],
    queryFn: () =>
      api.call(correct ? "corrections" : "notes", { path: { op, target: id }, query: { after } }),
  });
  return (
    <section>
      <h3>{correct ? "Corrections" : "Annotations"}</h3>
      {rows.isPending ? (
        "Loading…"
      ) : rows.error ? (
        <p role="alert">{message(rows.error)}</p>
      ) : !rows.data?.length ? (
        <p>None yet.</p>
      ) : (
        rows.data.map((row) => (
          <article key={row.id}>
            <p>{row.body}</p>
            {row.reason && <p>Reason · {row.reason}</p>}
            <small>
              {row.author === user && !row.service ? "You" : row.author} · v{row.version} ·{" "}
              {new Date(row.recorded_at).toLocaleString()}
            </small>
            <div className="row">
              <button onClick={() => setHistory(history === row.id ? "" : row.id)}>History</button>
              {canWrite && !row.service && row.author === user && (
                <button onClick={() => begin(correct, row)}>
                  Edit {correct ? "correction" : "note"}
                </button>
              )}
            </div>
            {history === row.id && (
              <History api={api} op={op} id={id} stream={row.id} correct={correct} />
            )}
          </article>
        ))
      )}
      {after && <button onClick={() => setAfter(undefined)}>First page</button>}
      {rows.data?.length === 50 && <button onClick={() => setAfter(rows.data?.at(-1)?.id)}>More</button>}
    </section>
  );
}
function History({
  api,
  op,
  id,
  stream,
  correct,
}: Pick<Props, "api" | "op" | "id"> & { stream: string; correct: boolean }) {
  const [after, setAfter] = useState(0);
  const list = useQuery({
    queryKey: ["revisions", id, stream, correct, after],
    queryFn: () =>
      api.call(correct ? "correction_history" : "note_history", {
        path: { op, target: stream },
        query: { after },
      }),
  });
  return (
    <div>
      {list.error ? (
        <p role="alert">{message(list.error)}</p>
      ) : list.isPending ? (
        "Loading history…"
      ) : (
        <ol start={after + 1}>
          {list.data?.map((item) => (
            <li key={item.version}>
              {item.body} {item.reason} · {item.author} · {new Date(item.recorded_at).toLocaleString()}
            </li>
          ))}
        </ol>
      )}
      {after > 0 && <button onClick={() => setAfter(0)}>First version</button>}
      {list.data?.length === 50 && <button onClick={() => setAfter(after + 50)}>More versions</button>}
    </div>
  );
}
