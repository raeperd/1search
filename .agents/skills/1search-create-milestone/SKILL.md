---
name: 1search-create-milestone
description: Create or update a GitHub milestone plan with gh CLI, keeping scope, acceptance scenarios, and delivery rules in its description.
url: https://github.com/mattpocock/skills/blob/main/skills/engineering/to-spec/SKILL.md
disable-model-invocation: true
---

Define one milestone from the current conversation. Its GitHub description is the canonical plan for product decisions and shared testing rules. Use `gh` CLI to create or update it when requested; discussion or draft-only requests stay local. Keep temporary drafts under `.scratch/` and keep the plan out of repository docs. Use [1search-create-issues](../1search-create-issues/SKILL.md) for requested issue publication.

## Process

1. Establish the milestone target.
   - Extract the goal, release scope, accepted decisions, exclusions, and requested output from the conversation. Preserve later corrections.
   - For release-scoped work, record the intended GitHub milestone/version in the target (for example, `v0.1.0`). The milestone is the release grouping; future issue titles stay outcome-focused without a version prefix.
   - Resolve the repository and milestone from the request and configured context. Read the existing milestone description with `gh api`, relevant documents such as `docs/`, and `AGENTS.md`. Reuse the matching milestone when updating.
   - Ask only about decisions that block a useful draft. Offer short A/B/C choices when alternatives help.
   - Completion: the repository, milestone target, draft-versus-publication intent, scope, and unresolved decisions are explicit.

2. Verify decision-changing facts.
   - Inspect current code and configuration before describing existing behavior. Read the relevant 1search technical skills (Effect, Electron, Svelte, Vite, tests) before committing to an approach in their area.
   - Research uncertain Electron, Effect, extension-host, lifecycle, or testing capabilities using installed declarations or primary sources. Distinguish verified behavior from proposed behavior.
   - Record a fallback only for a relevant capability gap; leave out speculative alternatives and implementation inventories.
   - Completion: each material technical claim has evidence or is clearly a proposal.

3. Write the milestone description.
   - Use the structure below for new descriptions; preserve an explicitly requested structure when editing.
   - Use concise bullets and comparison tables. Write each paragraph or list-item paragraph on one source line and let the editor wrap it.
   - Name module responsibilities, process boundaries (Electron main, preload, renderer, extension host), data ownership, and API behavior, including important failure/recovery semantics.
   - Pair each use case with one acceptance scenario; edge-case variants stay under that case. Use plain outcome descriptions instead of user-story boilerplate.
   - Link real issue numbers when issues exist. Otherwise use temporary local IDs; create tracker issues only through the issue skill.
   - Use absolute GitHub URLs for repository files and related milestones so links work in the milestone description. Link durable architecture guidance instead of duplicating it.
   - Completion: every in-scope outcome has acceptance coverage and clear ownership.

4. Specify shared testing and delivery rules.
   - State the public boundary under test. Prefer real Electron/UI tests for user workflows; label supporting unit or API checks as supplementary.
   - Define real components, controlled external boundaries, isolated fixtures (such as isolated user data), reproduction/debugging deliverables, and failure artifacts. Read `package.json` scripts instead of inventing commands.
   - Keep shared TDD and CI rules here: one scenario, behavioral failure, minimal implementation, then refactor green. Retain already-passing behavior as regression coverage.
   - Make release readiness depend on acceptance coverage and required checks, not a fixed PR count.
   - For multi-issue work, show implementation order and parallel groups. Prefer a compact arrow sequence such as `A → (B, C, D in parallel) → E → F`; use a dependency graph when relationships need more detail. Dependent issues become [gh-stack](../gh-stack/SKILL.md) layers.
   - Name the capabilities that make prerequisites necessary and any shared API or file ownership that needs coordination during parallel work. Include only real blockers; keep the order synchronized with GitHub blocking relationships when issues exist.
   - Completion: readers know what will prove the release works and how failures will be reproduced.

5. Publish and check.
   - Check scope, one-to-one mappings, links, formatting, current-versus-target claims, and that the implementation order covers every issue without dependency cycles.
   - For requested milestone creation or updates, follow [publishing with gh CLI](references/publishing.md). Existing authorization is sufficient; the description needs no separate approval or documentation PR.
   - For discussion or draft-only requests, return the draft or its `.scratch/` path and leave GitHub unchanged. A PR request alone does not authorize milestone publication.
   - Read back published content, verify the intended changes, and report the milestone URL and unresolved decisions. On failed publication, preserve the draft and report the failure.
   - Completion: the requested description is verified on GitHub, or the requested local draft is reviewable.

## Milestone-description structure

- Start with a short plain-text summary. GitHub already displays the milestone title, version, and status, so the description opens with prose. Use `##` for the sections below and `###` for subsections.
- Problem and intended outcome: one short paragraph each.
- Use cases and acceptance scenarios: a table with issue/local ID, outcome, and scenario.
- Implementation decisions: ownership and API decisions needed to begin implementation.
- Testing decisions: coverage, controlled boundaries, debugging, and release checks.
- Implementation workflow: dependency order, parallel work, the shared TDD loop, and issue/PR traceability.
- Out of scope: explicit exclusions.
- References or open decisions: include only when needed, with the reason to consult each reference.

Keep file layouts, large code snippets, repeated rationale, and superseded decisions out of the description unless a concrete decision requires them.
