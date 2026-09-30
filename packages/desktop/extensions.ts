import { utilityProcess } from "electron";
import { Effect, Schema } from "effect";
import { join } from "node:path";
import { Reply, type Query } from "../core/protocol";

export const makeExtensionHost = (directory: string) =>
  Effect.gen(function* () {
    const workers = new Set<ReturnType<typeof start>>();
    let current: ReturnType<typeof start> | undefined;
    yield* Effect.addFinalizer(() =>
      Effect.promise(async () => {
        for (const worker of workers) stop(worker);
        await Promise.all([...workers].map((worker) => worker.exited));
      }),
    );

    function start() {
      const child = utilityProcess.fork(join(__dirname, "extension-host.cjs"), [directory], {
        serviceName: "1search extensions",
      });
      const pending = new Map<
        number,
        { resolve(value: unknown): void; reject(error: HostError): void }
      >();
      let readyResolve = () => {};
      let readyReject = (_error: HostError) => {};
      const ready = new Promise<void>((resolve, reject) => {
        readyResolve = resolve;
        readyReject = reject;
      });
      const exited = new Promise<void>((resolve) => {
        child.once("exit", () => {
          readyReject(new HostError({ message: "Extension host stopped" }));
          for (const request of pending.values())
            request.reject(new HostError({ message: "Extension host stopped" }));
          pending.clear();
          workers.delete(worker);
          if (current === worker) current = undefined;
          resolve();
        });
      });
      const worker = { child, ready, pending, exited, stopping: false };
      workers.add(worker);
      child.on("error", () => stop(worker));
      child.on("message", (message: unknown) => {
        if (typeof message !== "object" || message === null) return;
        if ("type" in message && message.type === "ready") readyResolve();
        else if ("requestId" in message && typeof message.requestId === "number")
          pending.get(message.requestId)?.resolve(message);
      });
      return worker;
    }

    function stop(worker: ReturnType<typeof start>) {
      if (worker.stopping) return;
      worker.stopping = true;
      if (current === worker) current = undefined;
      const pid = worker.child.pid;
      worker.child.kill();
      const force = setTimeout(() => {
        if (pid && worker.child.pid === pid) {
          try {
            process.kill(pid, "SIGKILL");
          } catch {
            /* The process may have just exited. */
          }
        }
      }, 500);
      void worker.exited.then(() => clearTimeout(force));
    }

    const query = Effect.fn(function* (input: typeof Query.Type) {
      let worker: ReturnType<typeof start> | undefined;
      return yield* Effect.tryPromise({
        try: (signal) => {
          worker = current ?? start();
          current = worker;
          const owner = worker;
          return new Promise<unknown>((resolve, reject) => {
            const cleanup = () => {
              owner.pending.delete(input.requestId);
              signal.removeEventListener("abort", abort);
            };
            const abort = () => {
              cleanup();
              if (owner.child.pid) {
                try {
                  owner.child.postMessage({ type: "cancel", requestId: input.requestId });
                } catch {
                  /* Exit can race with cancellation. */
                }
              }
              reject(new HostError({ message: "Query cancelled" }));
            };
            owner.pending.set(input.requestId, {
              resolve: (value) => {
                cleanup();
                resolve(value);
              },
              reject: (error) => {
                cleanup();
                reject(error);
              },
            });
            signal.addEventListener("abort", abort, { once: true });
            if (signal.aborted) {
              abort();
              return;
            }
            void owner.ready
              .then(() => {
                if (!signal.aborted) owner.child.postMessage({ type: "query", query: input });
              })
              .catch(() => {
                cleanup();
                reject(new HostError({ message: "Extension host stopped" }));
              });
          });
        },
        catch: () =>
          new HostError({ message: "Extension host stopped. Search again to restart it." }),
      }).pipe(
        Effect.timeout(3000),
        Effect.catchTag("TimeoutError", () =>
          Effect.gen(function* () {
            const timedOut = worker;
            if (timedOut) yield* Effect.sync(() => stop(timedOut));
            return yield* Effect.fail(
              new HostError({ message: "Extension host timed out. Search again to restart it." }),
            );
          }),
        ),
        Effect.flatMap(Schema.decodeUnknownEffect(Reply)),
      );
    });
    return { query };
  });

class HostError extends Schema.TaggedError<HostError>()("HostError", { message: Schema.String }) {}
