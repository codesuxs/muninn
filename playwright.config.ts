import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./tests/e2e",
  webServer: [
    { command: "pnpm dev", url: "http://127.0.0.1:5173" },
    { command: "cargo run --locked -p muninn-server", url: "http://127.0.0.1:3000/health/ready", timeout: 120_000 }
  ]
});
