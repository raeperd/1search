# Snippets

A snippet is text you reuse, kept as a `.txt` or `.md` file in `~/.1search/snippets/`. Its name
is the file name without the extension, and its body is the file's text. The folder is read on
every search, so a new or edited file shows up at once.

The extension ships in `app/extensions/snippets`.

## Searching

Type two or more characters and the snippets whose name starts with them, has a word that starts
with them, has words whose initials start with them, or contains them are listed, in that order, at
most 6. The title is the name and the subtitle is the body's first non-blank line.

The keyword `snip` lists every snippet. `snip <text>` filters by name and also matches any snippet
whose body contains the text.

Enter pastes the body, with its placeholders filled in, into the app you were working in, as
[`onesearch.paste`](native-api.md#paste) does, so it also stays on the clipboard. The
`Copy to Clipboard` action copies it without pasting.

## Placeholders

| Token                     | Gives                                          |
| ------------------------- | ---------------------------------------------- |
| `{date}`                  | Today's date as `2026-12-02`                   |
| `{time}`                  | The time as `14:05`                            |
| `{clipboard}`             | What was on the clipboard before Enter         |
| `{date format="%d %B"}`   | The date in any `strftime` format              |
| `{argument}`              | Text you type after the name; see below        |
| `{argument name="who"}`   | The same, with a name to show while typing     |
| `{snippet:Signature}`     | The body of the snippet named `Signature`      |
| `{cursor}`                | Nothing; the caret is not moved there          |

Any other `{token}` stays in the text as written, so a typo is easy to spot.

### Arguments

Type the snippet's name, a space and the values: `sig Alice` fills the first argument of the
snippet named `sig` with `Alice`. Each word fills the next argument and the last argument takes
the remaining words, joined by single spaces. Repeats of one `name` share a value; each bare
`{argument}` is its own.

While an argument has no value the title shows its name, such as `sig who…`, so you see what to
type next. An argument left without a value is pasted as nothing.

### Including snippets

`{snippet:<name>}` puts in another snippet's body, matched by name without regard to case. It
goes one level deep: a `{snippet:...}` inside the included body stays as written, as does one
naming a snippet that does not exist.

## Front matter

A file may start with a block between two `---` lines. It is not part of the body. A `name:` line
in it, quoted or not, replaces the file name:

```markdown
---
name: "Meeting Notes"
---
## {date format="%A, %d %B"}
```
