# Working on 1search

## Commands

Cargo lives in `~/.cargo/bin`, which is not on the default `PATH`: `export PATH="$HOME/.cargo/bin:$PATH"`. Run cargo from `app/`.

A change is ready when these pass:

- `cargo fmt --check`
- `cargo clippy --all-targets -- -D warnings`
- `scripts/test-e2e.sh <name>`, for each test file `app/tests/<name>.rs` you touched. Extra arguments go to cargo test as a filter. The script waits for a machine-wide lock, because each test starts the real app with its global shortcut, menu bar item and the system clipboard.

## Tests

Tests are integration tests against the real app, driven through the harness in `app/tests/support` (`mod support; use support::*;`). Each feature gets its own file `app/tests/<feature>.rs`; leave other features' test files alone. Run only the file you touched. Test real behaviour end to end: real extension files, real system apps, real HTTP servers on localhost, never mocks.

## Features

- Write a feature as a Lua extension when the extension API can express it; reach for Rust only when it cannot.
- Each feature documents itself in `docs/features/<name>.md`. Edit `README.md` only when changing something it already covers.
- Tinycast (`~/ghq/github.com/abue-ammar/tinycast`) is a behaviour reference: read its user docs under `website/content/docs/` and nothing else. It is AGPL and this repo is MIT, so its Swift source stays unread and none of its code, text or assets are copied.

## Pull requests

Keep a pull request under about 300 changed lines; split larger work into a stack. A pure file move may exceed that.
