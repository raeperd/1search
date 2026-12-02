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
