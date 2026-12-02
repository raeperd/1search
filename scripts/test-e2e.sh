#!/bin/sh
# Usage: scripts/test-e2e.sh [name [cargo test filter args]]
# With a name, runs only app/tests/<name>.rs; without one, every test file.
# Each test starts the real app, which registers the global shortcut and a menu bar
# item and uses the system clipboard, so tests run under a machine-wide lock shared
# by every checkout. Compiling happens before taking the lock.
set -eu
cd "$(dirname "$0")/../app"
if [ $# -gt 0 ]; then
  target="--test $1"
  shift
else
  target="--tests"
fi
# shellcheck disable=SC2086
cargo test --no-run $target
# shellcheck disable=SC2086
exec lockf -k /tmp/1search-e2e.lock cargo test $target -- --test-threads=1 "$@"
