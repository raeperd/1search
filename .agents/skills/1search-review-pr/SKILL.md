---
name: 1search-review-pr
description: Review a 1search PR against its parent and run the requested Codex readiness workflow.
---

Pin the immediate parent and head SHAs; compare only that layer. Review standards and accepted requirements separately. Keep fixes on the owning branch and propagate lower-layer changes with gh-stack.

For requested publication and readiness, follow [gh-pr-ready-codex](../gh-pr-ready-codex/SKILL.md). Record the trigger ID, reviewed SHA, final green SHA, and decisions per PR so a resumed run does not send a second Codex request. If a prerequisite changes, rerun affected CI before marking dependent layers ready.

Completion: the reported readiness belongs to the verified head and base; blocked PRs remain drafts with evidence.
