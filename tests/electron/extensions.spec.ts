import { expect } from "@playwright/test";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { test } from "./fixtures";

test("loads a local provider without rebuilding and executes a selected result", async ({
  launcher,
  profile,
}, testInfo) => {
  const directory = join(profile, "extensions");
  await mkdir(directory);
  await writeFile(
    join(directory, "example.mjs"),
    `export default (api) => api.registerSearchProvider({ id: "example", search: (query) => query === "docs" ? [{ id: "home", title: "Example documentation", subtitle: "Local extension", url: "https://example.com/docs" }] : [] });`,
  );
  const page = await launcher.firstWindow();
  await page.getByRole("combobox").fill("docs");
  await expect(page.getByRole("option").first()).toContainText("Example documentation");
  await expect(page.getByRole("option")).toHaveCount(2);
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("option").nth(1)).toHaveAttribute("aria-selected", "true");
  await page.keyboard.press("ArrowUp");
  await expect(page.getByRole("option").first()).toHaveAttribute("aria-selected", "true");
  await page.screenshot({ path: testInfo.outputPath("launcher.png") });
  await page.getByRole("combobox").dispatchEvent("keydown", { key: "Escape", isComposing: true });
  await expect
    .poll(() =>
      launcher.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.isVisible()),
    )
    .toBe(true);
  await launcher.evaluate(({ shell }) => {
    shell.openExternal = async (url) => {
      process.env.ONESEARCH_TEST_OPENED = url;
    };
  });
  await page.keyboard.press("Enter");
  await expect
    .poll(() => launcher.evaluate(() => process.env.ONESEARCH_TEST_OPENED))
    .toBe("https://example.com/docs");
  await expect
    .poll(() =>
      launcher.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.isVisible()),
    )
    .toBe(false);
});

test("rejects stale selections and malformed query payloads", async ({ launcher }) => {
  const page = await launcher.firstWindow();
  await expect(page.getByRole("combobox")).toBeVisible();
  const rejected = await page.evaluate(async () => {
    const old = await window.desktop.query({ requestId: 100, text: "!gh swift" });
    await window.desktop.query({ requestId: 101, text: "!ㄴ 서울 날씨" });
    const stale = await window.desktop.execute({ requestId: 100, id: old.results[0].id }).then(
      () => false,
      () => true,
    );
    const malformed = await window.desktop.query({ requestId: 102, text: "x".repeat(4097) }).then(
      () => false,
      () => true,
    );
    return { stale, malformed };
  });
  expect(rejected).toEqual({ stale: true, malformed: true });
  await page.getByRole("combobox").fill("!ㄴ 서울 날씨");
  await expect(page.getByRole("option")).toContainText("search.naver.com");
});

test("cancels obsolete work and ignores late results", async ({ launcher, profile }) => {
  const directory = join(profile, "extensions");
  await mkdir(directory);
  const started = join(profile, "started");
  const aborted = join(profile, "aborted");
  const release = join(profile, "release");
  const completed = join(profile, "completed");
  await writeFile(
    join(directory, "slow.mjs"),
    `
    import { existsSync, writeFileSync } from "node:fs";
    export default (api) => api.registerSearchProvider({ id: "slow", search: (query, { signal }) => {
      const result = [{ id: "answer", title: query, subtitle: "Local", url: "https://example.com/" }];
      if (query !== "slow") return result;
      writeFileSync(${JSON.stringify(started)}, "yes");
      return new Promise((resolve) => {
        signal.addEventListener("abort", () => writeFileSync(${JSON.stringify(aborted)}, "yes"), { once: true });
        const timer = setInterval(() => {
          if (existsSync(${JSON.stringify(release)})) {
            clearInterval(timer); writeFileSync(${JSON.stringify(completed)}, "yes"); resolve(result);
          }
        }, 10);
      });
    } });
  `,
  );
  const page = await launcher.firstWindow();
  await page.getByRole("combobox").fill("slow");
  await expect.poll(() => readFile(started, "utf8").catch(() => "")).toBe("yes");
  await page.getByRole("combobox").fill("fast");
  await expect(page.getByRole("option").first()).toContainText("fast");
  await expect.poll(() => readFile(aborted, "utf8").catch(() => "")).toBe("yes");
  await writeFile(release, "yes");
  await expect.poll(() => readFile(completed, "utf8").catch(() => "")).toBe("yes");
  await expect(page.getByRole("option").first()).toContainText("fast");
  await expect(page.getByRole("option").filter({ hasText: "slow" })).toHaveCount(0);
});

test("recovers from crashed and blocked hosts and reaps its worker on Quit", async ({
  launcher,
  profile,
}) => {
  const directory = join(profile, "extensions");
  await mkdir(directory);
  await writeFile(
    join(directory, "failure.mjs"),
    `export default (api) => api.registerSearchProvider({ id: "failure", search: (query) => {
    if (query === "crash") process.exit(12);
    if (query === "hang") { while (true) {} }
    return [{ id: "ok", title: "Recovered", subtitle: "Local", url: "https://example.com/" }];
  } });`,
  );
  const page = await launcher.firstWindow();
  const input = page.getByRole("combobox");
  for (const query of ["crash", "hang"]) {
    await input.fill(query);
    await expect(page.getByRole("status")).toContainText("host unavailable", { timeout: 10_000 });
    await input.fill("recover");
    await expect(page.getByRole("option").first()).toContainText("Recovered");
  }
  await expect
    .poll(() =>
      launcher.evaluate(
        ({ app }) =>
          app.getAppMetrics().filter((metric) => metric.name === "1search extensions").length,
      ),
    )
    .toBe(1);
  const workerPids = await launcher.evaluate(({ app }) =>
    app
      .getAppMetrics()
      .filter((metric) => metric.name === "1search extensions")
      .map((metric) => metric.pid),
  );
  expect(workerPids).toHaveLength(1);
  const child = launcher.process();
  await launcher.close();
  expect(child.exitCode).toBe(0);
  for (const pid of workerPids) {
    await expect
      .poll(() => {
        try {
          process.kill(pid, 0);
          return true;
        } catch {
          return false;
        }
      })
      .toBe(false);
  }
});

test("clearing a CPU-blocked query terminates its worker without another query", async ({
  launcher,
  profile,
}) => {
  const directory = join(profile, "extensions");
  await mkdir(directory);
  const started = join(profile, "blocked");
  await writeFile(
    join(directory, "blocked.mjs"),
    `import { writeFileSync } from "node:fs";
    export default (api) => api.registerSearchProvider({ id: "blocked", search: () => {
      writeFileSync(${JSON.stringify(started)}, "yes"); while (true) {}
    } });`,
  );
  const page = await launcher.firstWindow();
  await page.getByRole("combobox").fill("hang");
  await expect.poll(() => readFile(started, "utf8").catch(() => "")).toBe("yes");
  const workers = await launcher.evaluate(({ app }) =>
    app
      .getAppMetrics()
      .filter((m) => m.name === "1search extensions")
      .map((m) => m.pid),
  );
  expect(workers).toHaveLength(1);
  await page.getByRole("combobox").fill("");
  for (const pid of workers) {
    await expect
      .poll(
        () => {
          try {
            process.kill(pid, 0);
            return true;
          } catch {
            return false;
          }
        },
        { timeout: 2500 },
      )
      .toBe(false);
  }
  await expect(page.getByRole("combobox")).toBeFocused();
});

test("keyboard selection stays visible in an overflowing result list", async ({
  launcher,
  profile,
}) => {
  const directory = join(profile, "extensions");
  await mkdir(directory);
  await writeFile(
    join(directory, "many.mjs"),
    `export default (api) => api.registerSearchProvider({ id: "many", search: () => Array.from({ length: 30 }, (_, i) => ({ id: String(i), title: "Item " + i, subtitle: "Local", url: "https://example.com/" })) });`,
  );
  const page = await launcher.firstWindow();
  await page.getByRole("combobox").fill("many");
  await expect(page.getByRole("option")).toHaveCount(31);
  await page.keyboard.press("ArrowUp");
  await expect(page.getByRole("option").last()).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("option").last()).toBeInViewport({ ratio: 1 });
});
