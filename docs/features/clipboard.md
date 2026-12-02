# Clipboard history

1search remembers the text you copy. Type `clip` to list it, newest first, and `clip <text>` to
show only the entries that contain that text. Each row shows the entry's first line, with its age
(`just now`, `5m ago`, `2h ago`, `3d ago`) and line count below. Enter pastes the entry into the
app you were working in, which needs the Accessibility permission, and makes it the newest. Without
the keyword, no entries are listed.

The action menu (⌘K) on a row has:

- **Copy to Clipboard** copies the entry without pasting it.
- **Paste as Plain Text** pastes the entry with the whitespace around it trimmed and every line
  ending turned into `\n`.
- **Pin** keeps the entry at the top of the list, and **Unpin** lets it go back. Pinned entries
  keep their order: copying a pinned entry again does not move it.
- **Delete Entry** removes the entry from the history.

## Turning it off

Set `"clipboard_history": false` in `~/.1search/config.json`. Nothing is recorded and `clip` lists
nothing until you set it back. The history file is kept.

## What it keeps

- Plain text only. Text longer than 32,000 characters is not recorded.
- The newest 200 entries, plus every pinned one. Copying text that is already in the history
  moves it to the top.
- Nothing from a copy the source app marks as private: password managers add
  `org.nspasteboard.ConcealedType` or `org.nspasteboard.TransientType` to a copy, and those copies
  are skipped.

The app checks the clipboard twice a second while it runs, and saves the history to
`clipboard.json` in its data folder (`~/.1search`, or `NATIVECAST_DATA_DIR`).

## For extensions

`onesearch.clipboard.history()` returns the entries, newest first, as
`{ { text = "...", at = <unix seconds> }, ... }`. `onesearch.clipboard.forget(text)` removes an
entry, and `onesearch.clipboard.pin(text, pinned)` pins or unpins it; `history()` lists pinned
entries first and has a `pinned` field. With the history turned off, `history()` is empty. The
`clip` keyword is the extension in `app/extensions/clipboard`.
