# Deeplinks

1search registers the `onesearch` URL scheme, so other apps, scripts and
browsers can open it with a search. The scheme is not `1search`, because a URL
scheme must start with a letter: macOS rejects `1search://` links before any
app sees them.

```sh
open "onesearch://search?text=calc"
```

`onesearch://search?text=<text>` shows the launcher with `<text>` typed and
searched, the same as typing it. Encode the text as in any URL query: `%20` or
`+` for a space, `%XX` for other characters. A keyword and a space, such as
`text=clip+`, opens that extension's list. `onesearch://settings` opens the
[settings window](config.md#settings-window). `onesearch://note/<name>` opens the
[notes window](notes.md) on that note, and an empty name starts a new note; a `/`
in the name is read as `-`. Other links are ignored.

The scheme is declared in the app bundle's `Info.plist` (`CFBundleURLTypes`,
written by `scripts/package.sh`), so links work for the packaged
`dist/1search.app` once macOS has seen it, not for a bare `cargo run`.

Tests send a link with the `open <url>` control command, which goes through the
same handler as a link from macOS.
