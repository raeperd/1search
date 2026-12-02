# Notes

Notes are plain Markdown files in `~/.1search/notes/`, one file per note. A note's name is its file
name without `.md`. There is no database and no extra file: the folder is the whole store, so notes
can be edited, synced or backed up with any other tool.

A name is one file in that folder and never a hidden one: wherever a text names a note, a `/` in it
becomes `-` and leading dots are dropped, so `a/b` names `a-b.md`. A file whose name starts with a
dot is not a note, in the launcher or in the window.

- `note` lists every note, most recently changed first. Each row shows the note's name and the first
  non-empty line of its text.
- `note <text>` lists the notes whose name or text contains the text, ignoring case, then a last row
  `Create note "<text>"`. Enter on it writes the note the text names with a `# <text>` heading and
  opens it. The row is left out when that note already exists, ignoring case.
- Enter on a note opens it in the notes window. Its ⌘K action `Open in Default Editor` opens the file
  in the app macOS uses for `.md` files.
- `note + <text>` offers one row, `Add to today's note`. Enter appends `- <text>` to
  `<yyyy-mm-dd>.md` for today's date, creating the file when it is missing, without opening an editor.
- Without the keyword, three or more characters list up to 3 notes whose names match best, then
  the `Show Notes` and `Create Note` rows when their names match.

## The notes window

The notes window floats above other windows and shows one note at a time, as plain Markdown text,
with the note's name in its title bar. Every edit saves the note's file, and so does closing the
window; there is no save command. Escape and ⌘W close it.

- ⌘P opens a switcher: the notes `note` lists whose name contains what you type, ignoring case, most
  recently edited first. Up and Down pick one, Enter or a click opens it, and Escape or ⌘P goes back.
- ⌘N starts a new note. It is named by its first line, without leading `#`, once that line ends or
  the window closes; a taken name gets a number, as in `Plan 2`. Renaming the line later keeps the
  file name.

In the launcher, without the keyword, `Show Notes` opens the window on the most recently edited note
and `Create Note` opens it on a new note. Both match by name, like applications.

Extensions open it with `onesearch.notes.open(name)`, and links with `onesearch://note/<name>`; an
empty name starts a new note.

`app/src/notes.rs` alone says which files are notes, in what order, and which file a name is. The
window, the link and the extension, through `onesearch.notes.list()` and `onesearch.notes.path(name)`,
all ask it. For tests, the `snapshot` control command prints `notesWindow`: the open note's name and
the switcher's rows, or null while the window is closed.

Like Tinycast's notes window, this one edits plain Markdown files with no database. Unlike it, the
editor shows the Markdown as typed rather than formatted.

The extension lives in `app/extensions/notes/init.lua` and ships with the app.
