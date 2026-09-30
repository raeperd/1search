---
name: 1search-implement-issue
description: Implement an accepted 1search issue or plan with Effect and scoped stacked pull requests.
---

Resolve the accepted scope and inspect the working tree. Record the base SHA for each layer. Read the relevant technical skills, including 1search-effect-ts for effectful work.

For dependent PRs use [gh-stack](../gh-stack/SKILL.md), creating the stack before edits. Implement one observable scenario at a time and keep its tests in that layer. Use the repository scripts to validate each layer before committing.

When publishing is requested, submit draft layers and follow [1search-review-pr](../1search-review-pr/SKILL.md) per PR. Completion: every accepted requirement has passing verification or a specific blocker, and PR bases match the intended dependency chain. Merge only when requested.
