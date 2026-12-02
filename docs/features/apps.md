# Applications

Typing a name lists matching applications; Enter opens the selected one.

## Where apps come from

The launcher looks in these scopes, on every search, so an app installed while it runs shows up at once:

- `/Applications`, `/System/Applications` and `~/Applications`, plus one level of subfolders (such as `Utilities`)
- `/System/Library/CoreServices/Applications` (Keychain Access, Archive Utility, …)
- Finder, at `/System/Library/CoreServices/Finder.app`
- `/System/Cryptexes/App/System/Applications`, where Safari really lives

When two installed copies have the same name, both are listed, and each subtitle shows the copy's version (`CFBundleShortVersionString`) before its path.

A scope is either a folder or a single `.app`. An app reachable through two scopes or through a link, like `/Applications/Safari.app`, is listed once, under the first path found.

For tests, `NATIVECAST_APP_DIRS` replaces the scopes with a `:`-separated list.

## Names an app is found by

- Its file name, without `.app`.
- `CFBundleDisplayName` and `CFBundleName` from its `Info.plist`, when they differ from the file name (`KakaoTalk` finds `카카오톡.app`).
- Its bundle identifier, typed whole or from the start, with or without the leading `com.`: `com.apple.calculator`, `apple.calc`. The start of an identifier counts only once the typed text has a dot, so `a` does not find every `apple.` app. An identifier never matches by scattered letters.
- For Hangul names, the initial consonants: `ㅋㅋㅇㅌ` finds `카카오톡`.

`Info.plist` is read once per app path and read again when the bundle's modification time changes, as it does when an update replaces the bundle.

## Ranking

Results rank by how well the name matches: the whole name, then the start of the name, the start of a word, the initials, anywhere in the name, and last the letters in order.

Two kinds of memory lift an app above an equal match. Both fade with a half-life of ten days, so recent and frequent opens count most.

- **Opens.** Every open adds a small lift for any search. Usage counts live in `~/.1search/usage.json`.
- **Picks.** Opening an app after typing some text teaches that text. Picking WhatsApp after typing `wha` lifts it for `w`, `wh` and `wha`, more than one plain open does, and not for unrelated text. Opening from an empty search teaches nothing. Picks live in `~/.1search/picks.json`, keyed by the lowercased text.

## Empty search

An empty search lists the favorites, then any app whose Date Added (as Finder shows it) is within the last five minutes and that was not opened yet, then the opened apps by how often and how recently they were opened.

## Actions on an app

Every application row has these actions besides opening the app:

- **Show in Finder** reveals the bundle.
- **Copy Path** copies the bundle's path.
- **Copy Bundle Identifier** copies its `CFBundleIdentifier`, for bundles that have one.

While the app runs, three more:

- **Quit** asks the app to quit, as from its menu.
- **Restart** quits it, waits up to five seconds, and opens it again. An app that does not quit in time is not reopened.
- **Force Quit** ends it at once.

Then the actions that change what search shows:

- **Add to Favorites**, or on a favorite **Remove from Favorites**, **Move Favorite Up** and **Move Favorite Down**. These edit `favorites` in the config file.
- **Hide from Search** adds the app to `hidden` in the config file.
- **Reset Ranking**, only when something was learned for the app, forgets its opens and picks.

Edits to the config file keep its other fields in their order; the file is saved again as indented JSON. The next search shows the change.

## Settings

Four fields in `~/.1search/config.json` shape the app results. Changes apply from the next search.

```json
{
  "app_dirs": ["~/Games", "/Volumes/Tools/Editor.app"],
  "aliases": { "Visual Studio Code": "vs" },
  "hidden": ["Chess"],
  "favorites": ["Safari", "Mail"]
}
```

- `app_dirs`: more scopes, added after the default ones. Each is a folder or a single `.app`; `~/` means the home folder.
- `aliases`: a short alias per app name. Typing the whole alias puts that app first, whatever was learned. The start of an alias ranks just above a name prefix. Scattered letters never match an alias. The alias shows in the row's subtitle before the path.
- `hidden`: app names that never appear in results.
- `favorites`: app names shown first on an empty search, in this order, before the suggested apps and not repeated among them.

Names are file names without `.app`, as shown in the results.
