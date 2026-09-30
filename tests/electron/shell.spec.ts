import { expect } from "@playwright/test";
import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { test } from "./fixtures";

test("launcher focuses input, dismisses, reopens, and quits", async ({ launcher }) => {
  const child = launcher.process();
  const page = await launcher.firstWindow();
  await expect(page.getByRole("combobox")).toBeFocused();
  expect(await page.evaluate(() => typeof window.desktop.dismiss)).toBe("function");
  expect(await page.evaluate(() => "require" in window)).toBe(false);
  expect(
    await launcher.evaluate(({ globalShortcut }) =>
      globalShortcut.isRegistered("Control+Alt+Space"),
    ),
  ).toBe(true);
  await page.keyboard.press("Escape");
  await expect
    .poll(() =>
      launcher.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.isVisible()),
    )
    .toBe(false);
  await launcher.evaluate(({ app }) => app.emit("activate"));
  await expect(page.getByRole("combobox")).toBeFocused();
  await launcher.close();
  expect(child.exitCode).toBe(0);
});

test("a foreign renderer cannot dismiss the launcher", async ({ launcher, profile }) => {
  const page = await launcher.firstWindow();
  await expect(page.getByRole("combobox")).toBeVisible();
  const preload = join(profile, "foreign.cjs");
  await writeFile(
    preload,
    `const { contextBridge, ipcRenderer } = require("electron"); contextBridge.exposeInMainWorld("attack", () => ipcRenderer.invoke("launcher:dismiss", { unexpected: true }).then(() => "allowed", () => "denied"));`,
  );
  const foreign = await launcher.evaluateHandle(async ({ BrowserWindow }, preload) => {
    const window = new BrowserWindow({ show: false, webPreferences: { preload, sandbox: true } });
    await window.loadURL("data:text/html,foreign");
    return window;
  }, preload);
  try {
    expect(
      await foreign.evaluate((window) => window.webContents.executeJavaScript("window.attack()")),
    ).toBe("denied");
    await expect(page.getByRole("combobox")).toBeVisible();
  } finally {
    await foreign.evaluate((window) => window.destroy());
  }
});
