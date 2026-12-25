import { defineConfig } from "@playwright/test";
export default defineConfig({
  testDir: "./explorer",
  use: { baseURL: "http://127.0.0.1:5189", trace: "off" },
  workers: 1,
});
