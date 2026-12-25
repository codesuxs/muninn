import type { components, operations } from "./schema";
import { routes } from "./routes";

export type Schema = components["schemas"];
type Name = Exclude<keyof operations, "live" | "ready" | "changes">;
type Args<N extends Name> = operations[N]["parameters"] &
  (operations[N] extends { requestBody: { content: { "application/json": infer B } } }
    ? { body: B }
    : { body?: never });
type Result<N extends Name> = operations[N]["responses"][200] extends {
  content: { "application/json": infer R };
}
  ? R
  : never;

export class Failure extends Error {
  constructor(
    public status: number,
    public version?: number,
  ) {
    super(
      (
        {
          400: "Check the fields and try again.",
          401: "Sign in again or check your credentials.",
          403: "Access denied. Check your role and operation status.",
          404: "Record unavailable.",
          409: version
            ? "Another edit was saved. Review version " + version + " before retrying."
            : "This conflicts with an existing record.",
          413: "Input exceeds the size limit.",
          429: "Busy. Try again shortly.",
        } as Record<number, string>
      )[status] ?? "Service unavailable. Check your connection and retry.",
    );
  }
}

export function client(token = "", expired = () => {}, denied = () => {}) {
  const controller = new AbortController();
  async function send(path: string, init: RequestInit) {
    const headers = new Headers(init.headers);
    if (token) headers.set("Authorization", "Bearer " + token);
    const response = await fetch(path, {
      ...init,
      headers,
      redirect: "error",
      cache: "no-store",
      credentials: "omit",
      signal: init.signal ?? AbortSignal.any([controller.signal, AbortSignal.timeout(15000)]),
    });
    controller.signal.throwIfAborted();
    if (!response.ok) {
      if (response.status === 401) expired();
      if (response.status === 403) denied();
      const error = await response.json().catch(() => null);
      throw new Failure(response.status, error?.current_version);
    }
    return response;
  }
  return {
    close: () => controller.abort(),
    scope: () => client(token, expired, denied),
    logout: () => client(token).call("logout", {}),
    async call<N extends Name>(name: N, args: Args<N>): Promise<Result<N>> {
      const [method, template] = routes[name];
      const path = template.replace(/\{(\w+)\}/g, (_, key) =>
        encodeURIComponent((args.path as Record<string, string>)[key]),
      );
      const query = new URLSearchParams();
      for (const [key, value] of Object.entries(args.query ?? {}))
        if (value != null && value !== "") query.set(key, String(value));
      const response = await send(path + (query.size ? "?" + query : ""), {
        method,
        headers: { ...args.header, ...(args.body ? { "Content-Type": "application/json" } : {}) },
        body: JSON.stringify(args.body),
      });
      const data = await response.json();
      controller.signal.throwIfAborted();
      return data;
    },
    async subscribe(
      op: string,
      mark: string,
      signal: AbortSignal,
      connected: () => void,
      change: (id: string, value: Schema["Change"]) => void,
    ) {
      const response = await send(routes.changes[1].replace("{op}", encodeURIComponent(op)), {
        headers: { "Last-Event-ID": mark, Accept: "text/event-stream" },
        signal: AbortSignal.any([signal, controller.signal]),
      });
      if (!response.body || !response.headers.get("content-type")?.startsWith("text/event-stream"))
        throw new Failure(503);
      connected();
      const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
      let buffer = "";
      try {
        for (;;) {
          const packet = await reader.read();
          if (packet.done) throw new Failure(503);
          buffer = (buffer + packet.value).replaceAll("\r\n", "\n");
          let end;
          while ((end = buffer.indexOf("\n\n")) >= 0) {
            const frame = buffer.slice(0, end);
            buffer = buffer.slice(end + 2);
            const fields = Object.fromEntries(
              frame
                .split("\n")
                .map((line) => [line.split(":")[0], line.slice(line.indexOf(":") + 1).trimStart()]),
            );
            if (fields.event === "revoked") {
              if (!signal.aborted && !controller.signal.aborted) denied();
              throw new Failure(403);
            }
            if (fields.event === "resync") return;
            if (fields.event === "change" && fields.id?.startsWith(op + ":"))
              change(fields.id, JSON.parse(fields.data));
          }
          if (buffer.length > 8192) throw new Failure(503);
        }
      } finally {
        await reader.cancel().catch(() => {});
      }
    },
  };
}
export type Api = ReturnType<typeof client>;
