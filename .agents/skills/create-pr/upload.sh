#!/bin/sh
# Usage: upload.sh <image>...
# Stores the images in the repository as a commit with no parent, kept by refs/pr-assets/<branch>,
# and prints one URL per image. The ref is neither a branch nor a tag, so it starts no build.
set -eu
branch=$(git branch --show-current)
repo=repos/$(gh repo view --json nameWithOwner --jq .nameWithOwner)
set -- "$@" --
while [ "$1" != -- ]; do
  blob=$(base64 -i "$1" | gh api "$repo/git/blobs" -f encoding=base64 -F content=@- --jq .sha)
  name=$(basename "$1")
  shift
  set -- "$@" -f "tree[][path]=$name" -f 'tree[][mode]=100644' -f 'tree[][type]=blob' -f "tree[][sha]=$blob"
done
shift
tree=$(gh api "$repo/git/trees" "$@" --jq .sha)
commit=$(gh api "$repo/git/commits" -f "message=Screenshots for $branch" -f "tree=$tree" --jq .sha)
gh api "$repo/git/refs/pr-assets/$branch" -X PATCH -f "sha=$commit" -F force=true --silent 2>/dev/null ||
  gh api "$repo/git/refs" -f "ref=refs/pr-assets/$branch" -f "sha=$commit" --silent
gh api "$repo/git/trees/$tree" --jq ".tree[].path | \"https://raw.githubusercontent.com/${repo#repos/}/$commit/\" + ."
