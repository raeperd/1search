---
name: gh-pr-ready-codex
description: Create a draft pull request, pass CI, handle one Codex review, and mark it ready.
disable-model-invocation: true
---

1. Follow [gh-pr-draft](../gh-pr-draft/SKILL.md).

   Completion: an open draft PR, its URL, and head SHA are recorded.

2. Follow [gh-pr-ci](../gh-pr-ci/SKILL.md).
   - Continue only when the result is `green`.
   - For `unrelated` or `blocked`, keep the PR as a draft and report the evidence.

   Completion: every reported check for the current head is passing or skipping.

3. Follow [gh-pr-review-codex](../gh-pr-review-codex/SKILL.md) once.
   - The review skill owns the only `@codex review` trigger in this workflow.
   - Continue only when every finding is accepted or rejected, accepted fixes are
     green, and no escalation remains.
   - Later head SHAs are intentionally not reviewed again.

   Completion: one Codex review cycle is handled and the final green head SHA is
   recorded.

4. Mark the final verified head ready for review.

   ```sh
   gh pr ready
   gh pr view --json headRefOid,isDraft,url
   ```

   Require the current head SHA to equal the final green SHA from step 3. Keep the
   PR as a draft when the review or CI result is blocked.

   Completion: `isDraft` is false and the ready PR URL is recorded.

## Final response

Report the PR URL, reviewed SHA, final head SHA, Codex decisions, CI iterations,
and readiness state.
