# Quicklinks

A quicklink is a saved destination: a web page, a search, an app deeplink, a file or a folder. Keep
them in `~/.1search/quicklinks.json`. The file is read on every search, so an edit applies at once.

```json
{
  "quicklinks": [
    { "name": "gh", "link": "https://github.com/search?q={argument}" },
    { "name": "Notes", "link": "~/Notes" }
  ]
}
```

A bare list of `{ "name", "link" }` objects works too.

## Finding one

Type the start of a quicklink's name, the start of any word in it, the initials of its words, or
any part of it, and its row appears with the name as title and the destination as subtitle. Better
matches come first. Enter opens it.

| Link | Opens as |
| --- | --- |
| starts with `~` or `/` | a file or folder |
| has a scheme: `https://…`, `slack://…`, `mailto:…` | as written |
| a domain without a scheme: `github.com/user` | `https://` + link |

## Managing them

`ql` lists every quicklink, pinned ones first, then by name; `ql <text>` filters them by name.
`ql add <name> <link>` offers `Create quicklink "<name>"`, which adds it to `quicklinks.json` (and
creates the file). The link is the last word. A name or link already saved is refused with a row
saying so. Once the file exists, Google and DuckDuckGo are no longer offered.

Each saved quicklink's row has these actions (⌘K):

| Action | Does |
| --- | --- |
| Copy Link | copies the link with its placeholders as written |
| Pin / Unpin | sets `"pinned": true` in the file, so `ql` lists it first |
| Duplicate | adds `<name> copy` with the same link after it |
| Delete | removes it, after asking |
| Open With Default App | opens it with the default app; only on a quicklink with an `app` |

`"app": "Firefox"` on a quicklink opens it with that application, as `open -a Firefox` does.

## Placeholders

| Placeholder | Value |
| --- | --- |
| `{argument}`, `{query}` | the text typed after the name |
| `{argument name="Repository"}` | a named argument; `Repository…` shows in the title until it is typed |
| `{argument default="rust"}` | `rust` when nothing is typed |
| `{clipboard}` | the clipboard text; with an empty clipboard the row says so and does not open |
| `{date}` | today, as `2026-12-02` |
| `{date format="EEEE dd MMMM"}` | today in that pattern: `yyyy`, `MM`, `MMMM`, `dd`, `EEEE`, `HH`, `mm` |

Type `gh rust` to open the `gh` quicklink with `rust` filled in. With several arguments, each takes
one word after the name, in the order they appear in the link, and the last takes the rest:
`https://github.com/{argument name="Owner"}/{argument name="Repository"}` named `repo` opens
`github.com/rust-lang/rust` for `repo rust-lang rust`. Arguments with the same name share a value.

Values put into a web link or deeplink are percent-encoded; values put into a file path are not.
`| raw` turns encoding off for one value: `{argument | raw}`, `{clipboard | raw}`.

## Fallbacks

For every search, each quicklink with an `{argument}` adds a row `Search <name> for "<text>"` that
fills in everything you typed as its first argument. All quicklinks rows come after every other
source's results.

With no `quicklinks.json`, Google and DuckDuckGo are offered this way.

The extension lives in `app/extensions/quicklinks/init.lua` and ships with the app.
