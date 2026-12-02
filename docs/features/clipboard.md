# Clipboard history

1search remembers the text you copy. Type `clip` to list it, newest first, and `clip <text>` to
show only the entries that contain that text. Each row shows the entry's first line, with its age
(`just now`, `5m ago`, `2h ago`, `3d ago`) and line count below. Enter pastes the entry into the
app you were working in, which needs the Accessibility permission, and makes it the newest. Without
the keyword, no entries are listed.

The action menu (⌘K) on a row has **Copy to Clipboard**, which copies the entry without pasting
it, and **Delete Entry**, which removes it from the history.

## What it keeps

- Plain text only. Text longer than 32,000 characters is not recorded.
- The newest 200 entries. Copying text that is already in the history moves it to the top.
- Nothing from a copy the source app marks as private: password managers add
  `org.nspasteboard.ConcealedType` or `org.nspasteboard.TransientType` to a copy, and those copies
  are skipped.

The app checks the clipboard twice a second while it runs, and saves the history to
`clipboard.json` in its data folder (`~/.1search`, or `NATIVECAST_DATA_DIR`).

## For extensions

`onesearch.clipboard.history()` returns the entries, newest first, as
`{ { text = "...", at = <unix seconds> }, ... }`. `onesearch.clipboard.forget(text)` removes an
entry. The `clip` keyword is the extension in `app/extensions/clipboard`.
