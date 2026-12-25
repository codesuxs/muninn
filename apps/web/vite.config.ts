import { defineConfig } from "vite";

const port =
  ({ demo: 3018, explorer: 3019 } as Record<string, number>)[process.env.MUNINN_PROFILE ?? ""] ?? 3000;
export default defineConfig({
  server: {
    cors: false,
    proxy: { "/api/v1/": "http://127.0.0.1:" + port },
  },
});
