import { Effect, Layer, ManagedRuntime, Schema } from "effect";
import { readdir } from "node:fs/promises";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import registerBangs from "../../extensions/bangs";
import { createRegistry } from "../core/registry";
import { HostMessage } from "../core/protocol";

const runtime = ManagedRuntime.make(Layer.empty);
const registry = createRegistry();
registerBangs(registry);
const queries = new Map<number, AbortController>();
const warnings: string[] = [];
const port = process.parentPort;
if (!port) throw new Error("Extensions must run in the Electron utility process");

void runtime
  .runPromise(
    Effect.gen(function* () {
      const directory = process.argv[2];
      if (directory) {
        const entries = yield* Effect.tryPromise({
          try: () => readdir(directory, { withFileTypes: true }),
          catch: (error) => error,
        }).pipe(
          Effect.catch((error) => {
            if (!(error instanceof Error && "code" in error && error.code === "ENOENT"))
              warnings.push("Could not read local extensions");
            return Effect.succeed([]);
          }),
        );
        for (const entry of entries
          .filter((e) => e.isFile() && e.name.endsWith(".mjs"))
          .sort((a, b) => a.name.localeCompare(b.name))
          .slice(0, 19)) {
          yield* Effect.tryPromise({
            try: async () => {
              const module: unknown = await import(pathToFileURL(join(directory, entry.name)).href);
              if (
                !module ||
                typeof module !== "object" ||
                !("default" in module) ||
                typeof module.default !== "function"
              )
                throw new Error("Missing extension factory");
              await module.default({ registerSearchProvider: registry.registerSearchProvider });
            },
            catch: () => `Could not load ${entry.name.slice(0, 100)}`,
          }).pipe(
            Effect.catch((message) =>
              Effect.sync(() => {
                warnings.push(message);
              }),
            ),
          );
        }
      }
      port.on("message", (event: { data: unknown }) => {
        void runtime
          .runPromise(Schema.decodeUnknownEffect(HostMessage)(event.data))
          .then((message) => {
            if (message.type === "cancel") {
              queries.get(message.requestId)?.abort();
              port.postMessage({ type: "cancelled", requestId: message.requestId });
              return;
            }
            const { requestId, text } = message.query;
            const controller = new AbortController();
            queries.get(requestId)?.abort();
            queries.set(requestId, controller);
            void runtime
              .runPromise(registry.search(text), { signal: controller.signal })
              .then(
                (reply) => {
                  if (!controller.signal.aborted)
                    port.postMessage({
                      requestId,
                      results: reply.results,
                      warnings: [...warnings, ...reply.warnings].slice(0, 50),
                    });
                },
                () => {
                  if (!controller.signal.aborted)
                    port.postMessage({
                      requestId,
                      results: [],
                      warnings: ["Extension query failed"],
                    });
                },
              )
              .finally(() => {
                if (queries.get(requestId) === controller) queries.delete(requestId);
              });
          })
          .catch(() => {});
      });
      port.postMessage({ type: "ready" });
    }),
  )
  .catch(() => process.exit(1));

process.on("SIGTERM", () => {
  for (const controller of queries.values()) controller.abort();
  void runtime.dispose().finally(() => process.exit(0));
});
