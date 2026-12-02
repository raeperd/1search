# Applications

Typing a name lists matching applications; Enter opens the selected one.

## Where apps come from

The launcher looks in these scopes, on every search, so an app installed while it runs shows up at once:

- `/Applications`, `/System/Applications` and `~/Applications`, plus one level of subfolders (such as `Utilities`)
- `/System/Library/CoreServices/Applications` (Keychain Access, Archive Utility, …)
- Finder, at `/System/Library/CoreServices/Finder.app`
- `/System/Cryptexes/App/System/Applications`, where Safari really lives

A scope is either a folder or a single `.app`. An app reachable through two scopes or through a link, like `/Applications/Safari.app`, is listed once, under the first path found.

For tests, `NATIVECAST_APP_DIRS` replaces the scopes with a `:`-separated list.

## Ranking

Results rank by how well the name matches: the whole name, then the start of the name, the start of a word, the initials, anywhere in the name, and last the letters in order.

Two kinds of memory lift an app above an equal match. Both fade with a half-life of ten days, so recent and frequent opens count most.

- **Opens.** Every open adds a small lift for any search. Usage counts live in `~/.1search/usage.json`.
- **Picks.** Opening an app after typing some text teaches that text. Picking WhatsApp after typing `wha` lifts it for `w`, `wh` and `wha`, more than one plain open does, and not for unrelated text. Opening from an empty search teaches nothing. Picks live in `~/.1search/picks.json`, keyed by the lowercased text.
