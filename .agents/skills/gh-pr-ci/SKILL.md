---
name: gh-pr-ci
description: Wait for pull request CI and fix failures caused by the current changes until it passes.
disable-model-invocation: true
---

1. Resolve the open PR and capture its current head SHA.

   ```sh
   gh auth status
   gh pr view --json number,headRefName,headRefOid,isDraft,state,url
   ```

   Completion: the open PR number, URL, draft state, and `checked_sha` are
   recorded.

2. Wait for every check reported for `checked_sha` to finish.

   ```sh
   gh pr checks <pr-number> --watch
   gh pr checks <pr-number> \
     --json bucket,name,state,workflow,link,startedAt,completedAt
   ```

   Treat `pass` and `skipping` as terminal success. Inspect `fail` and `cancel`;
   continue waiting while any check is `pending`.

   Completion: every reported check for `checked_sha` has reached a terminal
   state.

3. Inspect every unsuccessful check and classify its cause.

   ```sh
   gh run list --commit "$checked_sha" \
     --json databaseId,name,status,conclusion,url
   gh run view <run-id> --log-failed
   ```

   - **PR-caused:** the failure reproduces against the PR or the logs connect it
     to changed behavior, code, tests, generated output, or configuration.
   - **Unrelated:** evidence connects the failure to infrastructure, an external
     dependency, the base branch, or another change outside this PR.
   - **Uncertain:** evidence does not support either classification.

   Open a check's `link` when it is not a GitHub Actions run. Treat an uncertain
   failure as a blocker and report what evidence is missing.

   Completion: every unsuccessful check has a classification and supporting
   evidence.

4. Fix PR-caused failures, verify locally, commit, and push.
   - Change only what is necessary for failures caused by the PR.
   - Run the failing command locally when it is available.
   - Stage only the fix and preserve unrelated working-tree changes.

   ```sh
   git diff --check
   git add <files>
   git commit -m "<message>"
   git push
   ```

   Capture the new PR head SHA and return to step 1. Each push starts a new CI
   iteration.

   Completion: the fix is pushed and the next iteration uses the new head SHA.

5. Finish only against the current PR head.
   - Return `green` when every check is `pass` or `skipping` and the PR head still
     equals `checked_sha`.
   - When the head changed outside this iteration, return to step 1 with the new
     SHA.
   - Return `unrelated` or `blocked` with evidence instead of changing unrelated
     code.
   - Preserve the PR's draft state.

   ```sh
   gh pr view --json headRefOid,isDraft,url
   ```

   Completion: the result, final checked SHA, CI iterations, fixes, and evidence
   are recorded.

## Final response

Report the PR URL, result (`green`, `unrelated`, or `blocked`), final checked SHA,
CI fixes, and any remaining failed checks.
