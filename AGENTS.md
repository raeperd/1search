# 1search

Use Effect for effectful application logic. Before changing it, read [.agents/skills/1search-effect-ts/SKILL.md](.agents/skills/1search-effect-ts/SKILL.md). Keep pure parsing/ranking and Svelte UI logic in plain TypeScript.

Keep application wiring in one composition root per process. Export only what another module needs. Keep one-use functions and types with their consumer. Introduce services and layers for real dependencies rather than wrapping every function.

Validate process messages with schemas. Keep privileged operations in Electron main or the owned extension host. Resource acquisition must have a matching cleanup path. The renderer sees serializable values and narrow preload capabilities.

Read the relevant repository skills before changing Electron, Svelte, Vite, or tests. Use the installed declarations as the API authority. Avoid unchecked type assertions and any; narrow or decode external values.

Use Conventional Commit titles. Keep behavior and its tests in the same PR. For stacked work, create layers with [gh-stack](.agents/skills/gh-stack/SKILL.md) before editing and keep changes on their owning layer. For requested Codex readiness, follow [gh-pr-ready-codex](.agents/skills/gh-pr-ready-codex/SKILL.md) once per PR.
