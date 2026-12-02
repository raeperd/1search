# Clipboard history

1search remembers the text, files and images you copy. Type `clip` to list it, newest first, and `clip <text>` to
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

Type `clip text`, `clip file` or `clip image`, with or without more text after it, to list only that kind.

## Files

Files you copy in Finder are kept as a list of their paths, up to 32 per copy; the files are not
copied. A row shows the file's name, or `N files`, with the folder of the first file below it. Enter
puts the files back on the clipboard and pastes them, so an app that takes files receives the files.
**Paste as Plain Text** pastes their paths instead, one per line.

## Images

A copied image, such as a screenshot, is saved as a PNG file in `clipboard/` in the data folder. Its
row shows `Image <width>×<height>`, with the image as the icon, and is found by that title. Enter
puts the image back on the clipboard and pastes it. An image has no text, so **Paste as Plain Text**
pastes it as an image too. When an image's entry leaves the history, through **Delete Entry** or
the 200-entry limit, its file is deleted.

## Colours

A copied colour written as `#RRGGBB`, `#RGB`, `rgb(r, g, b)` or `hsl(h, s%, l%)` shows its other two
notations in the subtitle, such as `rgb(255, 87, 51) · hsl(11, 100%, 60%)` for `#FF5733`, and a
swatch as its icon. The swatches are small SVG files in `clipboard/colors/` in the data folder.

## What it keeps

- Plain text, files and images. When a copy has both text and an image, the text is kept. Text longer than 32,000 characters is not recorded.
- The newest 200 entries, plus every pinned one. Copying text that is already in the history
  moves it to the top.
- Nothing from a copy the source app marks as private: password managers add
  `org.nspasteboard.ConcealedType` or `org.nspasteboard.TransientType` to a copy, and those copies
  are skipped.

The app checks the clipboard twice a second while it runs, and saves the history to
`clipboard.json` in its data folder (`~/.1search`, or `NATIVECAST_DATA_DIR`).

## For extensions

`onesearch.clipboard.history()` returns the entries, newest first, as
`{ { text = "...", kind = "text", at = <unix seconds>, pinned = false }, ... }`. A `kind = "file"`
entry's `text` is its paths, one per line; a `kind = "image"` entry's `text` is its PNG file, and
`size` holds its `width` and `height` in pixels. `onesearch.clipboard.copy(entry)` puts an entry from
`history()` back on the clipboard, files as files, and `onesearch.clipboard.paste(entry)` also
pastes it into the app in front. `onesearch.clipboard.forget(text)` removes an
entry, and `onesearch.clipboard.pin(text, pinned)` pins or unpins it; `history()` lists pinned
entries first and has a `pinned` field; with the history turned off, `history()` is empty. The
`clip` keyword is the extension in `app/extensions/clipboard`.
