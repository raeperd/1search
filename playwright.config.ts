import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "tests/electron",
  workers: 1,
  timeout: 30_000,
  use: { trace: "retain-on-failure", screenshot: "only-on-failure" },
});
