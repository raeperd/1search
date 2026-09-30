---
name: 1search-svelte-core-bestpractices
description: Review Svelte reactivity, keyboard interactions, cleanup, and rendering performance.
---

Use derived state for values computed from other state. Reserve effects for external synchronization and release subscriptions in cleanup. Use stable result IDs as keyed list identities. Reject asynchronous responses for obsolete queries.

Respect IME composition before handling Enter, Escape, and selection shortcuts. Associate input labels and active result state with accessible markup. Keep untrusted result text as text, never injected HTML.

Completion: state has one owner, subscriptions are released, and query updates do not execute or select stale results.
