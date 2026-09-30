---
name: gh-pr-review-codex
description: Request and handle one Codex review for the current pull request.
disable-model-invocation: true
---

1. Resolve the current PR and request one review.

   ```sh
   gh auth status
   gh pr view --json number,title,url,state,headRefName,headRefOid

   read -r pr_number reviewed_sha < <(
     gh pr view --json number,headRefOid --jq '[.number, .headRefOid] | @tsv'
   )
   read -r trigger_id triggered_at trigger_url < <(
     gh api --method POST \
       "repos/{owner}/{repo}/issues/$pr_number/comments" \
       -f body='@codex review' \
       --jq '[.id, .created_at, .html_url] | @tsv'
   )
   ```

   This skill sends exactly one `@codex review` comment. Later commits remain
   intentionally unreviewed by Codex in this run.

   Completion: the PR, `reviewed_sha`, and single trigger comment are recorded.

2. Wait until Codex returns 👍 or a review for `reviewed_sha`.

   ```sh
   gh api "repos/{owner}/{repo}/issues/comments/$trigger_id/reactions" \
     --jq '.[] |
       select(.user.login | startswith("chatgpt-codex-connector")) |
       .content'

   read -r review_id review_url < <(
     gh api --paginate \
       "repos/{owner}/{repo}/pulls/$pr_number/reviews?per_page=100" \
       --jq ".[] |
         select(.user.login | startswith(\"chatgpt-codex-connector\")) |
         select(.commit_id == \"$reviewed_sha\") |
         select(.submitted_at > \"$triggered_at\") |
         [.id, .html_url] | @tsv"
   )
   ```

   👀 means acknowledged, not finished. A changed PR head does not start another
   Codex review.

   When Codex returns 👍 without a review, record a no-findings result and skip
   the finding and thread steps.

   Completion: 👍 or a matching review ID and URL are recorded.

3. Classify every finding as accepted, rejected, or escalated.

   ```sh
   gh api \
     "repos/{owner}/{repo}/pulls/$pr_number/reviews/$review_id/comments" \
     --jq '.[] | {id,path,line,body,html_url}'
   ```

   - Accept a valid finding and fix it.
   - Reject an invalid, unnecessary, or out-of-scope finding with concrete
     reasoning or evidence.
   - Escalate a finding that requires product judgment or remains uncertain.

   Completion: every finding has a decision; escalations and their URLs are
   recorded.

4. Push accepted fixes and stabilize CI once all findings are classified.
   - Run relevant local verification and `git diff --check`.
   - Stage only accepted fixes, commit, and push them.
   - When a push occurs, follow
     [gh-pr-ci](../gh-pr-ci/SKILL.md) and continue only when it returns `green`.
   - Do not request another Codex review after any fix.

   ```sh
   git diff --check
   git add <files>
   git commit -m "<message>"
   git push
   ```

   Completion: accepted fixes are pushed and green, or no code change was needed;
   the final head SHA is recorded.

5. Reply to every finding and resolve every concluded review thread.
   - For accepted findings, include the fix commit and verification result.
   - For rejected findings, include the decision and evidence.
   - Leave escalated findings unresolved and report them.

   ```sh
   gh api --method POST \
     "repos/{owner}/{repo}/pulls/$pr_number/comments/$comment_id/replies" \
     -f body='<decision, reasoning or result, and verification>'
   ```

   Find the GraphQL thread containing each accepted or rejected REST comment ID,
   call `resolveReviewThread`, and require the returned `isResolved` value to be
   true. A reply alone does not resolve a thread.

   ```sh
   thread_id="$(
     gh api graphql --paginate \
       -F owner='{owner}' \
       -F name='{repo}' \
       -F number="$pr_number" \
       -f query='
         query(
           $owner: String!
           $name: String!
           $number: Int!
           $endCursor: String
         ) {
           repository(owner: $owner, name: $name) {
             pullRequest(number: $number) {
               reviewThreads(first: 100, after: $endCursor) {
                 nodes {
                   id
                   comments(first: 100) { nodes { databaseId } }
                 }
                 pageInfo { hasNextPage endCursor }
               }
             }
           }
         }' \
       --jq ".data.repository.pullRequest.reviewThreads.nodes[] |
         select(any(.comments.nodes[]; .databaseId == $comment_id)) |
         .id" |
     head -n 1
   )"

   test -n "$thread_id"

   resolved="$(
     gh api graphql \
       -F threadId="$thread_id" \
       -f query='
         mutation($threadId: ID!) {
           resolveReviewThread(input: {threadId: $threadId}) {
             thread { id isResolved }
           }
         }' \
       --jq '.data.resolveReviewThread.thread.isResolved'
   )"

   test "$resolved" = true
   ```

   Completion: accepted and rejected findings have replies and resolved threads;
   escalated findings remain unresolved.

6. Report the single review cycle.
   - Include the trigger, review result, decisions, resolved threads, CI result,
     `reviewed_sha`, and final head SHA.
   - Preserve the PR's draft state.

   Completion: the report makes any post-review code changes explicit and no
   second Codex trigger was sent.
