import { _electron as electron, test as base, type ElectronApplication } from "@playwright/test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { resolve, join } from "node:path";

export const test = base.extend<{ launcher: ElectronApplication; profile: string }>({
  // Playwright requires destructuring to discover fixture dependencies.
  // oxlint-disable-next-line no-empty-pattern
  profile: async ({}, use) => {
    const profile = await mkdtemp(join(tmpdir(), "1search-test-"));
    try {
      await use(profile);
    } finally {
      await rm(profile, { recursive: true, force: true });
    }
  },
  launcher: async ({ profile }, use) => {
    const env: Record<string, string> = { ONESEARCH_USER_DATA: profile };
    for (const [key, value] of Object.entries(process.env)) {
      if (value !== undefined && key !== "ELECTRON_RUN_AS_NODE" && !key.startsWith("ONESEARCH_"))
        env[key] = value;
    }
    const app = await electron.launch({
      args: [resolve("dist/desktop/main.cjs")],
      cwd: tmpdir(),
      env,
    });
    const child = app.process();
    try {
      await use(app);
    } finally {
      if (child.exitCode === null) await app.close();
    }
  },
});
