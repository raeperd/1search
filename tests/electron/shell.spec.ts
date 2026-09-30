import { _electron as electron, expect, test } from "@playwright/test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { resolve, join } from "node:path";

test("launcher focuses input, dismisses, reopens, and quits", async () => {
  const profile = await mkdtemp(join(tmpdir(), "1search-shell-"));
  const env: Record<string, string> = { ONESEARCH_USER_DATA: profile };
  for (const [key, value] of Object.entries(process.env)) {
    if (value !== undefined && key !== "ELECTRON_RUN_AS_NODE" && key !== "ONESEARCH_USER_DATA")
      env[key] = value;
  }
  const app = await electron.launch({
    args: [resolve("dist/desktop/main.cjs")],
    cwd: tmpdir(),
    env,
  });
  const child = app.process();
  try {
    const page = await app.firstWindow();
    await expect(page.getByRole("combobox")).toBeFocused();
    expect(await page.evaluate(() => typeof window.desktop.dismiss)).toBe("function");
    expect(await page.evaluate(() => "require" in window)).toBe(false);
    expect(
      await app.evaluate(({ globalShortcut }) => globalShortcut.isRegistered("Control+Alt+Space")),
    ).toBe(true);
    await page.keyboard.press("Escape");
    await expect
      .poll(() =>
        app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.isVisible()),
      )
      .toBe(false);
    await app.evaluate(({ app }) => app.emit("activate"));
    await expect(page.getByRole("combobox")).toBeFocused();
    await app.close();
    expect(child.exitCode).toBe(0);
  } finally {
    if (child.exitCode === null) await app.close();
    await rm(profile, { recursive: true, force: true });
  }
});
