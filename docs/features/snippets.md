# Snippets

A snippet is text you reuse, kept as a `.txt` or `.md` file in `~/.1search/snippets/`. Its name
is the file name without the extension, and its body is the file's text. The folder is read on
every search, so a new or edited file shows up at once.

The extension ships in `app/extensions/snippets`.

## Searching

Type two or more characters and the snippets whose name starts with them, or has a word that
starts with them, are listed: name prefixes first, at most 6. The title is the name and the
subtitle is the body's first non-blank line.

The keyword `snip` lists every snippet. `snip <text>` filters by name and also matches any snippet
whose body contains the text.

Enter copies the body to the clipboard with its placeholders filled in.

## Placeholders

| Token                     | Gives                                          |
| ------------------------- | ---------------------------------------------- |
| `{date}`                  | Today's date as `2026-12-02`                   |
| `{time}`                  | The time as `14:05`                            |
| `{clipboard}`             | What was on the clipboard before Enter         |
| `{date format="%d %B"}`   | The date in any `strftime` format              |

Any other `{token}` stays in the text as written, so a typo is easy to spot.

## Front matter

A file may start with a block between two `---` lines. It is not part of the body. A `name:` line
in it, quoted or not, replaces the file name:

```markdown
---
name: "Meeting Notes"
---
## {date format="%A, %d %B"}
```
