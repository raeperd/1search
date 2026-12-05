# Use a bundled Lua 5.4 subprocess, not mlua, to run extensions

## Context

Rust must call Lua extensions, not the other way around. Previously `mlua` 0.12 embedded Lua in-process and bound 13 Rust callbacks (`native.*`) into every extension VM.

The options are a bundled Lua 5.4 subprocess over stdin/stdout JSON, `mlua`, raw Lua 5.4 C FFI, or system `lua`/`luajit` from `PATH`. All four keep extensions in Lua and isolate each extension from the others.

## Decision

Use a bundled Lua 5.4 subprocess, not mlua.

| | Bundled Lua 5.4 subprocess | `mlua` | Raw C FFI | System `lua`/`luajit` |
|---|---|---|---|---|
| Dependency direction | One-way (OS-enforced) | Two-way (`native.*`) | One-way by convention | One-way (OS-enforced) |
| Lua linked in `luacast` | None | `mlua` + `liblua` | `liblua` + `unsafe` FFI | None |
| Self-contained `.app` | Yes (+315 KB `lua`) | Yes | Yes | No (macOS ships none) |
| Lua 5.4 (`//`, `utf8`) | Yes (5.4.9) | Yes (5.4.9) | Yes (5.4.9) | Not on LuaJIT (5.1) |
| Cancel stuck code | Process-group `SIGKILL` | Hook + poll | Instruction hook | Process-group `SIGKILL` |
| Call boundary | Stdin/stdout JSON | In-process | In-process | Stdin/stdout JSON |
| Cost | `lua.c` (92 lines), `build.rs` (23), Lua JSON/plist | Already built (`mlua`, `ureq`, `plist`) | Manual `unsafe` stack FFI | Port to 5.1 or require Homebrew |

- One-way enforcement, zero Lua linkage in `luacast`, a self-contained `.app`, and Lua 5.4 support decided it.
- `mlua` and raw C FFI win call latency and single-binary packaging, but both link C Lua into Rust and cannot enforce the boundary at the OS level.
- We ran both `mlua` (on `main`) and the bundled Lua 5.4 subprocess (passing the e2e suite and `scripts/package.sh`); we did not build raw C FFI or port extensions to LuaJIT 5.1.

## Consequences

- `scripts/package.sh` must bundle and sign `Contents/MacOS/lua` alongside `luacast`.
- Host actions (`clipboard`, `paste`, `link`, `config_set`) return as JSON effects after each call instead of running mid-callback.
- Only `app/src/extensions.rs`, `app/src/api.lua`, `app/lua.c`, `app/build.rs`, and `scripts/package.sh` know about the subprocess; reversing touches only those.
- Revisit if per-keystroke JSON serialization becomes a noticeable lag or macOS notarization blocks a helper binary in `Contents/MacOS/`.
