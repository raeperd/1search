# Notes

Notes are plain Markdown files in `~/.1search/notes/`, one file per note. A note's name is its file
name without `.md`. There is no database and no extra file: the folder is the whole store, so notes
can be edited, synced or backed up with any other tool.

- `note` lists every note, most recently changed first. Each row shows the note's name and the first
  non-empty line of its text.
- `note <text>` lists the notes whose name or text contains the text, ignoring case, then a last row
  `Create note "<text>"`. Enter on it writes `<text>.md` with a `# <text>` heading and opens it. The
  row is left out when a note with that name already exists, ignoring case.
- Enter on a note opens it in the notes window. Its ⌘K action `Open in Default Editor` opens the file
  in the app macOS uses for `.md` files.
- `note + <text>` offers one row, `Add to today's note`. Enter appends `- <text>` to
  `<yyyy-mm-dd>.md` for today's date, creating the file when it is missing, without opening an editor.
- Without the keyword, three or more characters list up to 3 notes whose name starts with the text.

## The notes window

The notes window floats above other windows and shows one note at a time, as plain Markdown text,
with the note's name in its title bar. Every edit saves the note's file, and so does closing the
window; there is no save command. Escape and ⌘W close it.

Extensions open it with `onesearch.notes.open(name)`, and links with `onesearch://note/<name>`.

Like Tinycast's notes window, this one edits plain Markdown files with no database. Unlike it, the
editor shows the Markdown as typed rather than formatted.

The extension lives in `app/extensions/notes/init.lua` and ships with the app.
