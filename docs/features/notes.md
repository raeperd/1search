# Notes

Notes are plain Markdown files in `~/.1search/notes/`, one file per note. A note's name is its file
name without `.md`. There is no database and no extra file: the folder is the whole store, so notes
can be edited, synced or backed up with any other tool.

- `note` lists every note, most recently changed first. Each row shows the note's name and the first
  non-empty line of its text.
- `note <text>` lists the notes whose name or text contains the text, ignoring case, then a last row
  `Create note "<text>"`. Enter on it writes `<text>.md` with a `# <text>` heading and opens it. The
  row is left out when a note with that name already exists, ignoring case.
- Enter on a note opens its file in your default editor for Markdown files.
- `note + <text>` offers one row, `Add to today's note`. Enter appends `- <text>` to
  `<yyyy-mm-dd>.md` for today's date, creating the file when it is missing, without opening an editor.
- Without the keyword, three or more characters list up to 3 notes whose name starts with the text.

Tinycast edits its notes in its own floating Markdown editor. 1search keeps the same storage model,
plain Markdown files, but opens a note in the app macOS uses for `.md` files instead of an editor of
its own.

The extension lives in `app/extensions/notes/init.lua` and ships with the app.
