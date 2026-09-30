import {
  app,
  BrowserWindow,
  globalShortcut,
  ipcMain,
  Menu,
  shell,
  type IpcMainInvokeEvent,
} from "electron";
import { Effect, Fiber, Layer, ManagedRuntime, Schema } from "effect";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { Query, Reply, Selection, isWebURL } from "../core/protocol";
import { makeExtensionHost } from "./extensions";

class DesktopError extends Schema.TaggedError<DesktopError>()("DesktopError", {
  message: Schema.String,
}) {}

app.setName("1search");
app.setPath("userData", process.env.ONESEARCH_USER_DATA ?? join(app.getPath("appData"), "1search"));

const runtime = ManagedRuntime.make(
  Layer.effectDiscard(
    Effect.gen(function* () {
      yield* Effect.tryPromise({
        try: () => app.whenReady(),
        catch: () => new DesktopError({ message: "Electron could not start" }),
      });
      const renderer = pathToFileURL(join(__dirname, "../renderer/index.html")).href;
      const window = yield* Effect.acquireRelease(
        Effect.sync(
          () =>
            new BrowserWindow({
              width: 680,
              height: 430,
              show: false,
              frame: false,
              resizable: false,
              alwaysOnTop: true,
              backgroundColor: "#17191f",
              webPreferences: {
                preload: join(__dirname, "preload.cjs"),
                contextIsolation: true,
                nodeIntegration: false,
                sandbox: true,
              },
            }),
        ),
        (window) =>
          Effect.sync(() => {
            if (!window.isDestroyed()) window.destroy();
          }),
      );
      const host = yield* makeExtensionHost(join(app.getPath("userData"), "extensions"));
      let active: Fiber.Fiber<Reply> | undefined;
      let latest: Reply | undefined;
      const authorize = (event: IpcMainInvokeEvent) =>
        event.senderFrame === window.webContents.mainFrame && event.senderFrame?.url === renderer
          ? Effect.void
          : Effect.fail(new DesktopError({ message: "Unknown launcher frame" }));
      const show = () => {
        window.show();
        window.focus();
      };
      const toggle = () => {
        if (window.isVisible()) window.hide();
        else show();
      };
      window.on("close", (event) => {
        event.preventDefault();
        window.hide();
      });
      window.webContents.on("will-navigate", (event) => event.preventDefault());
      window.webContents.setWindowOpenHandler(() => ({ action: "deny" }));
      window.webContents.session.setPermissionRequestHandler((_contents, _permission, callback) =>
        callback(false),
      );

      yield* Effect.acquireRelease(
        Effect.sync(() => {
          ipcMain.handle("launcher:dismiss", (event, input: unknown) =>
            runtime.runPromise(
              Effect.gen(function* () {
                yield* authorize(event);
                yield* Schema.decodeUnknownEffect(Schema.Void)(input);
                latest = undefined;
                if (active) yield* Fiber.interrupt(active);
                window.hide();
              }),
            ),
          );
          ipcMain.handle("launcher:query", (event, input: unknown) =>
            runtime.runPromise(
              Effect.gen(function* () {
                yield* authorize(event);
                const query = yield* Schema.decodeUnknownEffect(Query)(input);
                latest = undefined;
                if (active) yield* Fiber.interrupt(active);
                if (!query.text.trim())
                  return { requestId: query.requestId, results: [], warnings: [] };
                const task = yield* Effect.forkChild(
                  host.query(query).pipe(
                    Effect.catch(() =>
                      Effect.succeed({
                        requestId: query.requestId,
                        results: [],
                        warnings: ["Extension host unavailable. Search again to restart it."],
                      }),
                    ),
                  ),
                );
                active = task;
                const reply = yield* Fiber.join(task);
                if (active === task && reply.requestId === query.requestId) latest = reply;
                return reply;
              }),
            ),
          );
          ipcMain.handle("launcher:execute", (event, input: unknown) =>
            runtime.runPromise(
              Effect.gen(function* () {
                yield* authorize(event);
                const selection = yield* Schema.decodeUnknownEffect(Selection)(input);
                const result =
                  latest?.requestId === selection.requestId
                    ? latest.results.find((result) => result.id === selection.id)
                    : undefined;
                if (!result || !isWebURL(result.url))
                  return yield* Effect.fail(
                    new DesktopError({ message: "Result is no longer available" }),
                  );
                latest = undefined;
                yield* Effect.tryPromise({
                  try: () => shell.openExternal(result.url),
                  catch: () =>
                    new DesktopError({ message: "Could not open the selected destination" }),
                });
                window.hide();
              }),
            ),
          );
          app.on("activate", show);
          app.on("window-all-closed", keepAlive);
        }),
        () =>
          Effect.sync(() => {
            ipcMain.removeHandler("launcher:dismiss");
            ipcMain.removeHandler("launcher:query");
            ipcMain.removeHandler("launcher:execute");
            app.removeListener("activate", show);
            app.removeListener("window-all-closed", keepAlive);
          }),
      );
      const shortcut = process.env.ONESEARCH_SHORTCUT ?? "Control+Alt+Space";
      yield* Effect.acquireRelease(
        Effect.try({
          try: () => globalShortcut.register(shortcut, toggle),
          catch: () => new DesktopError({ message: `Invalid shortcut: ${shortcut}` }),
        }).pipe(
          Effect.flatMap((registered) =>
            registered
              ? Effect.void
              : Effect.fail(new DesktopError({ message: `Shortcut unavailable: ${shortcut}` })),
          ),
        ),
        () => Effect.sync(() => globalShortcut.unregister(shortcut)),
      );
      Menu.setApplicationMenu(
        Menu.buildFromTemplate([
          {
            label: "1search",
            submenu: [{ label: "Show launcher", click: show }, { role: "quit" }],
          },
          { role: "editMenu" },
        ]),
      );
      yield* Effect.tryPromise({
        try: () => window.loadURL(renderer),
        catch: () => new DesktopError({ message: "Could not load launcher" }),
      });
      show();
    }),
  ),
);

let quitting = false;
app.on("before-quit", (event) => {
  event.preventDefault();
  if (quitting) return;
  quitting = true;
  void runtime.dispose().then(
    () => app.exit(0),
    (error: unknown) => {
      console.error("Launcher cleanup failed", error);
      app.exit(1);
    },
  );
});
void runtime.runPromise(Effect.void).catch(async (error: unknown) => {
  console.error("Launcher startup failed", error);
  await runtime.dispose();
  app.exit(1);
});

function keepAlive() {}
