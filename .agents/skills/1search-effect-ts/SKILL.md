---
name: 1search-effect-ts
description: Implement effectful launcher logic, resource ownership, schemas, cancellation, and typed failures with the pinned Effect version.
---

Read [runtime and resources](references/runtime.md) for process startup, Electron callbacks, and extension execution. Read [schemas and errors](references/schema.md) when crossing IPC or extension interfaces. Read [testing](references/testing.md) for Effect tests.

Check the installed package declarations before using an unfamiliar API. This repository uses Effect 4 beta; Effect 3 examples may be incompatible. Pin compatible Effect companion releases and verify their peer dependencies. Add platform packages only for capabilities actually used.

Keep parsing and ranking pure. Use Effect for asynchronous application operations and typed expected errors. Define a service only for a cohesive dependency. Compose layers at the owning process entry point; keep one-use operations local.

Completion: new effectful behavior has explicit error and resource ownership, passes relevant tests, and uses the installed API. An optional source checkout may help research, but installed declarations are sufficient; no personal filesystem layout is required.
