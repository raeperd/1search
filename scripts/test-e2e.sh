#!/bin/sh
# Usage: scripts/test-e2e.sh [name [cargo test filter args]]
# With a name, runs only app/tests/<name>.rs; without one, every test file.
# Each test starts the real app, which registers the global shortcut and a menu bar
# item and uses the system clipboard, so tests run under a machine-wide lock shared
# by every checkout. Compiling happens before taking the lock.
set -eu
cd "$(dirname "$0")/../app"
name=${1:-*}
[ $# -gt 0 ] && shift
cargo test --no-run --test "$name"
exec lockf -k /tmp/1search-e2e.lock cargo test --test "$name" -- --test-threads=1 "$@"
