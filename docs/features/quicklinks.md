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

Type the start of a quicklink's name, or the start of any word in it, and its row appears with the
name as title and the destination as subtitle. Enter opens it.

| Link | Opens as |
| --- | --- |
| starts with `~` or `/` | a file or folder |
| has a scheme: `https://…`, `slack://…`, `mailto:…` | as written |
| a domain without a scheme: `github.com/user` | `https://` + link |

## Placeholders

| Placeholder | Value |
| --- | --- |
| `{argument}`, `{query}` | the text typed after the name |
| `{clipboard}` | the clipboard text |
| `{date}` | today, as `2026-12-02` |

Type `gh rust` to open the `gh` quicklink with `rust` filled in. Values put into a web link or
deeplink are percent-encoded; values put into a file path are not.

## Fallbacks

For every search, each quicklink with an `{argument}` adds a row `Search <name> for "<text>"` that
fills in everything you typed. The extension sets `fallback = true`, so once the app supports that flag its rows come after every other source's results.

With no `quicklinks.json`, Google and DuckDuckGo are offered this way.

The extension lives in `app/extensions/quicklinks/init.lua` and ships with the app.
