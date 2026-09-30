---
name: 1search-electron
description: Implement Electron main, preload, IPC, window lifecycle, extension utility processes, and desktop integration tests.
---

Read the installed Electron declarations. Keep application wiring in main. Wait for readiness before native calls and register handlers before loading the renderer.

Keep context isolation and renderer sandboxing enabled, with Node integration disabled. Expose named capability methods through preload, never raw ipcRenderer. Validate IPC payloads and the sending frame in main. Constrain navigation and new windows; validate external URLs before opening them.

Own windows, shortcuts, listeners, and utility processes explicitly. Closing the launcher hides it; Quit disposes application resources and exits. Handle activation and shutdown through the same owner. Load built assets independently of the caller's working directory.

Verify through Playwright Electron tests with isolated user data. Completion: development and built asset loading work, IPC rejects invalid callers and data, and owned resources exit on Quit.
