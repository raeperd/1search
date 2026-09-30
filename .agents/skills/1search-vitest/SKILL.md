---
name: 1search-vitest
description: Test pure query behavior and Effect application operations.
---

Read [Effect testing](../1search-effect-ts/references/testing.md) for effectful behavior. Use ordinary Vitest for pure parsing and ranking.

Test public outcomes with literal expected examples. Keep meaningful regression cases beside the owning module. Exercise real external interfaces when feasible and inject only external dependencies. Use virtual time for timeouts where possible.

Completion: the new scenario fails before its implementation and passes afterward, alongside existing regression cases.
