# Effect testing

Use @effect/vitest for Effect programs. Use its scoped effect tests and test clock for lifecycle and timeout cases. Share a layer only when tests intentionally share its lifetime; otherwise give each test its own resources.

Test query results, errors, cancellation, and release through the public interface. Keep Electron integration in Playwright, using the real preload and main handlers. Verify actual process exit for owned workers; a cleanup callback being called is insufficient.

Check @effect/vitest peer dependencies when upgrading Effect or Vitest. The current Effect beta supports Vitest 4; choosing the newest Vitest major without checking compatibility breaks the toolchain.
