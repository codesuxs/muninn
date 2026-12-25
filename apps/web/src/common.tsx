import { useRef, useState, type ReactNode } from "react";
import { Failure } from "../../../packages/api-client";
export { client, Failure, type Api, type Schema } from "../../../packages/api-client";
export const field = (data: FormData, key: string) => String(data.get(key) ?? "");
export const message = (e: unknown) =>
  e instanceof Failure ? e.message : "Connection failed. Please try again.";
export function Form({
  children,
  submit,
  label,
  done,
}: {
  children: ReactNode;
  submit: (data: FormData) => Promise<void>;
  label: string;
  done?: string;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [status, setStatus] = useState("");
  const lock = useRef(false);
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault();
        if (lock.current) return;
        lock.current = true;
        setBusy(true);
        setError("");
        setStatus("");
        try {
          await submit(new FormData(e.currentTarget));
          setStatus(done ?? "");
        } catch (error) {
          setError(message(error));
        } finally {
          lock.current = false;
          setBusy(false);
        }
      }}
    >
      {children}
      <button className="primary" disabled={busy}>
        {busy ? "Working…" : label}
      </button>
      {error && <p role="alert">{error}</p>}
      {status && <p role="status">{status}</p>}
    </form>
  );
}
export function Brand() {
  return (
    <div className="brand">
      <svg aria-hidden="true" width="46" height="42" viewBox="0 0 52 48">
        <path fill="currentColor" d="M0 2 25 16 38 9 52 17 39 18 32 35 8 46 19 28 6 20 20 22Z" />
        <circle cx="38" cy="14" r="1.6" fill="white" />
      </svg>
      <h1>Muninn</h1>
    </div>
  );
}
export function uuid7() {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  let now = Date.now();
  for (let i = 5; i >= 0; i--) {
    bytes[i] = now % 256;
    now = Math.floor(now / 256);
  }
  bytes[6] = (bytes[6] & 15) | 112;
  bytes[8] = (bytes[8] & 63) | 128;
  return Array.from(
    bytes,
    (n, i) => ([4, 6, 8, 10].includes(i) ? "-" : "") + n.toString(16).padStart(2, "0"),
  ).join("");
}
