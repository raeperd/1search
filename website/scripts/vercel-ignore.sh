#!/bin/sh
# Vercel's Ignored Build Step, run from website/: exit 0 skips the build, exit 1 builds.
# A pull request builds when it changes website/ against main; main builds when website/ changed
# since its last deployment. When git cannot tell, it builds.
if [ "$VERCEL_GIT_COMMIT_REF" = main ]; then
  base=$VERCEL_GIT_PREVIOUS_SHA
else
  git fetch --quiet --depth=100 "https://github.com/$VERCEL_GIT_REPO_OWNER/$VERCEL_GIT_REPO_SLUG.git" main && base=$(git merge-base FETCH_HEAD HEAD)
fi
echo "Comparing website/ with ${base:-nothing}"
[ -n "$base" ] && git diff --quiet "$base" HEAD -- . || exit 1
