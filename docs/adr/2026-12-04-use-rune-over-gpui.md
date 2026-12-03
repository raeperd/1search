---
status: accepted
date: 2026-12-04
---

# Use Rune, not GPUI, for the launcher UI

## Context

The launcher window must take keystrokes while the previous app stays active, or `onesearch.paste` sends Cmd+V to the wrong app. On macOS that needs a non-activating `NSPanel`. The UI runs on [Rune](https://github.com/anomalyco/rune), which has no release. [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui) is the mature alternative.

## Decision

Keep Rune. Do not port to GPUI.

| | Rune | GPUI |
|---|---|---|
| Non-activating panel | `launcher_panel()` preset | `WindowKind::PopUp`, generic |
| Showing the launcher | hidden and retained, first frame drawn before show | no preset, untested |
| Global shortcut | built in | needs another crate |
| IME | yes | yes |
| Accessibility | AccessKit | AccessKit |
| Release | none, pinned `dev` commit | `gpui` 0.2.2 on crates.io |
| Track record | created 2026-10-22, no shipped app | ships Zed |
| Cost to 1search | none | rewrite about 1,360 lines |

- Rune wins the three rows a launcher depends on: the panel, how it shows, and the shortcut.
- GPUI wins on maturity only. That does not justify a rewrite that adds no feature.
- The GPUI column comes from reading its source. We have not built a GPUI launcher.

## Consequences

- A Rune bump can break the build, and the eight `[patch.crates-io]` lines move with it.
- Rune calls stay in `main.rs`, `settings.rs` and `placement.rs`, so a later port touches only those.
- Revisit if Rune's `dev` branch goes three months without a commit, or drops the launcher preset.
