---
name: 1search-playwright
description: Test or inspect the actual Electron launcher using Playwright.
---

Use Playwright's Electron launcher for desktop acceptance tests, not a browser page that bypasses preload and IPC. Build first. Give each scenario an isolated user-data directory and extension directory. Launch the real main entry point and render real Svelte content.

Synchronize on visible state or process events, not fixed sleeps. Keep production handlers intact. Observe graceful process exit before fallback cleanup. Capture screenshots or traces on failure. OS-level Spaces, global shortcut delivery, and IME composition still need explicit manual verification when automation cannot exercise them.

Completion: the scenario passes through the real process interface and leaves no owned test process or temporary profile behind.
