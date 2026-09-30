---
name: gh-pr-draft
description: Create a generic draft pull request for the current changes.
disable-model-invocation: true
---

1. Resolve the repository state and intended PR scope.
   - Inspect the current branch, commits, diff, and working tree.
   - Keep unrelated working-tree changes out of the commit and PR.
   - If the branch already has a PR, report it. Continue only when it is a draft;
     stop when it is already ready for review.

   ```sh
   git status --short
   git log --oneline origin/HEAD..HEAD
   git diff origin/HEAD... --stat
   gh pr view --json number,isDraft,state,url 2>/dev/null || true
   ```

   Completion: the intended changes are identified and no ready PR already owns
   the branch.

2. Write the title and body.
   - Follow the repository's PR template when one exists.
   - Otherwise use concise `Summary` and `Testing` sections.
   - Describe the outcome and motivation; leave file-by-file detail to the diff.
   - Record only verification that actually ran.

   Completion: the title and body accurately describe the intended changes and
   verification.

3. Commit and push the intended changes.
   - Stage only files in this PR's scope.
   - Run `git diff --check` before committing.
   - Push the current branch and set its upstream when needed.

   ```sh
   git diff --check
   git add <files>
   git commit -m "<message>"
   git push -u origin HEAD
   ```

   Completion: the intended changes are committed and the remote branch matches
   the local head.

4. Create the draft PR, or reuse the draft found in step 1.

   ```sh
   gh pr create --draft --title "<title>" --body-file <body-file>
   gh pr view --json headRefOid,isDraft,state,url
   ```

   Completion: the PR is open, `isDraft` is true, and its head SHA and URL are
   recorded.

## Final response

Show the draft PR URL returned by:

```sh
gh pr view --json url --jq .url
```
