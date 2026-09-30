# Runtime and resources

Use a single ManagedRuntime at each process entry point when Electron or worker callbacks invoke Effect programs repeatedly. Compose its layer once and dispose the runtime on shutdown. Convert Effect to promises only at these framework interfaces.

Acquire listeners, shortcuts, child processes, and subscriptions with scoped finalizers. Finalizers must tolerate partial startup and repeated shutdown. Keep one owner per resource. Interruption of an async extension must propagate to its AbortSignal; ignoring a signal must not let late results replace a newer query. A CPU-blocked worker requires host-side termination, not just cooperative cancellation.

Use typed expected failures for user-visible conditions. Keep defects distinguishable from expected errors. Retry only operations that can safely repeat; executing a selected action is not automatically retryable.

Use Effect's built-in concurrency and resource primitives before creating wrappers. Verify their exact signatures in the pinned package. Reference: https://effect.website/docs/ and the installed effect package declarations.
