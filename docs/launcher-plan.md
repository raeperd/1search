# Launcher foundation

Build a lightweight macOS launcher with Electron, Svelte, TypeScript, and Effect. The core owns query dispatch, result selection, and extension lifecycle. Features register providers. Keep native rendering, account sync, AI, databases, and extension marketplaces outside this milestone.

## Stack

1. `launcher/foundation` removes the Astro application while preserving bang search and Korean overrides. Establish a checked TypeScript workspace, Effect dependencies, repository skills, and regression tests.
2. `launcher/electron-shell` adds main/preload and a static Svelte renderer. Effect owns lifecycle and IPC. The launcher toggles through a global shortcut, focuses input, dismisses with Escape, and quits cleanly. Verify built asset loading and real Electron behavior.
3. `launcher/extensions` introduces a small provider contract and an owned utility process. Load bundled bangs and a local external extension without rebuilding. Handle obsolete queries, cancellation, timeouts, failures, and cleanup. Verify failures leave the launcher usable.

## Verification seams

Test bang resolution with known input/output examples. Test Electron through the actual main/preload/renderer with isolated user data. Test extension behavior through the query/action protocol and real worker process. Use Effect tests for asynchronous behavior and scoped resources. Keep English and Korean input composition in the desktop verification checklist.

Each PR targets its immediate parent and includes its own tests. Publish drafts, pass CI, request one Codex review per PR, resolve findings, and mark only the final verified head ready. Do not merge as part of this milestone.
