# 1search

An open-source launcher for macOS. Press a shortcut, type, and one list shows apps, calculations,
settings panes, windows, files and whatever your extensions return. Enter does the top row's action.

The launcher is one Rust process. The UI is built with [Rune](https://github.com/anomalyco/rune),
and most features past application search are extensions in embedded Lua 5.4. The bundled ones
live in `app/extensions/`, and yours go in `~/.1search/extensions/`. The launcher reloads a file the
moment you save it, so you can ask an AI agent to write an extension and use it right away.

## Building and running

You need macOS on Apple silicon, Rust, and the Xcode command line tools.

```sh
scripts/package.sh       # builds dist/1search.app and dist/1search.dmg
open dist/1search.app    # 1S appears in the menu bar
scripts/test-e2e.sh      # the end-to-end tests: the real app, real extension files
```

Press Control+Option+Space, or pick Open 1search from the `1S` menu, and start typing. The app you
were in stays in front while the launcher is open and gets the keyboard back when it closes.
Settings live in `~/.1search/config.json`, and changes apply when you save the file.

`scripts/verify-hotkey-focus.sh` covers what the tests cannot reach, the real shortcut and Korean
IME typing. Run it on an unlocked screen.

## Features

Rows from every source share one list, sorted by score. A direct answer such as `2+2` beats a name
match, and the apps you open often move up. [Ranking](docs/features/ranking.md) has the scale.

A keyword such as `emoji` or `clip` followed by a space runs only that extension.

### Launching and the window

- [Applications](docs/features/apps.md). Type part of an app's name and press Enter to open it. An
  empty search lists the apps you open most.
- [Keys](docs/features/keys.md). Arrows or Control-N/P move the selection, Command-K opens a row's
  action menu, and Command-1 to 9 pick a row from an empty search. The hotkey can also be a double
  tap of a modifier, such as `"hotkey": "double:cmd"`. A `hotkeys` entry gives a search its own
  shortcut, and `{ "run": "left half" }` runs that search's top row without showing the launcher.
- [Config file](docs/features/config.md). `~/.1search/config.json` sets the hotkey, theme, window
  size and more. Command-, or the `1search Settings` row opens a settings window that writes the
  same file, and the first start opens it on a welcome with the permissions 1search needs.
  `"window_mode": "compact"` opens the launcher as just its search field, `"launch_at_login": true`
  starts 1search when you log in, and `"drag_to_move": true` lets you drag the launcher to where it
  should open.
- [Sections](docs/features/sections.md). An empty search lists your favorite apps and suggestions
  under headings, and a keyword search can group its rows the same way.
- [Menu bar](docs/features/menu-bar.md). The `1S` item opens the launcher, the clipboard history
  and the settings. `"menu_bar": false` removes it.
- [Deeplinks](docs/features/deeplinks.md). `open "onesearch://search?text=calc"` shows the launcher
  with that text searched, and `onesearch://note/<name>` opens a note. This only works for the
  packaged app.
- [1search commands](docs/features/app-commands.md). 1search Settings, Open Config File, Open
  Extensions Folder, Export Backup, Import Backup and Check for Updates are rows like any other.
- [Turning extensions off](docs/features/disabled-extensions.md). List names under `disabled` in the
  config, such as `["calculator"]`, or flip their switches in the settings window, and those
  extensions are not loaded.
- [Fallbacks](docs/features/fallbacks.md). Below every search, rows such as `Search Files for
  "<text>"` and `Define "<text>"` hand the text to another extension.

### Answers

- [Calculator](docs/features/calculator.md). `2+2`, `12% of 80`, unit and currency conversions,
  dates and time zones. Enter copies the result, and `calc` alone shows the history.
- [Open in Browser](docs/features/browser.md). Type an address such as `github.com` and Enter opens
  it in the default browser.
- [Define Word](docs/features/dictionary.md). `define apple` shows the entry from the dictionaries on
  your Mac. Enter copies the definition.
- [Emoji and symbols](docs/features/emoji.md). `emoji rocket` lists matching emoji. Enter pastes one
  into the app you were in, and `emoji` alone shows your pinned and most used ones.

### Your Mac

- [System Settings panes](docs/features/settings.md). `blue` lists Bluetooth, and `wifi` finds Wi-Fi.
  Enter opens that pane.
- [System actions](docs/features/system.md). `lock` lists Lock Screen. There are also Sleep, volume,
  media keys, Empty Trash and more. The destructive ones ask before they run.
- [Window management](docs/features/windows.md). `left half`, `max` and `center` move and resize the
  focused window of the app you were in. The config can add a gap around windows, cycle a half
  through thirds, and name custom sizes such as `Reading` that become commands.
- [Switch windows](docs/features/switcher.md). `win` lists open windows, front to back, and Enter
  brings one forward. Plain searches also list up to five matching windows.
- [Search menu bar items](docs/features/menu.md). `menu export` lists the front app's menu commands
  that contain "export". Enter clicks one.
- [Apple Shortcuts](docs/features/shortcuts.md). Type a shortcut's name, or `shortcut` for all of
  them, and Enter runs it.
- [Uninstall an app](docs/features/uninstall.md). `uninstall <name>` finds the app's leftovers in
  `~/Library`. After you confirm, it moves them and the app to the Trash.

The window commands, the switcher, menu search and pasting all need the Accessibility permission;
[Native API](docs/features/native-api.md) lists which calls do. Snippet expansion and a double-tap
hotkey also need Input Monitoring.

### Your text and files

- [Clipboard history](docs/features/clipboard.md). `clip` lists what you copied, newest first, and
  Enter pastes an entry. Copied files, images and colours are kept too. The ⌘K menu can pin, delete
  or paste as plain text.
- [Snippets](docs/features/snippets.md). Put `.txt` or `.md` files in `~/.1search/snippets/`, type a
  name, and Enter pastes the body with placeholders such as the date filled in.
- [Snippet expansion](docs/features/snippets-expansion.md). Give a snippet a `keyword: ;sig` and set
  `"snippet_expansion": true`. Typing `;sig` in any app then replaces it with the body.
- [Notes](docs/features/notes.md). Markdown files in `~/.1search/notes/`, edited in a floating notes
  window. `note <text>` finds or creates one, `note + <text>` appends a line to today's note, and
  `Show Notes` opens the window on the last note you edited.
- [File search](docs/features/files.md). `file invoice` asks Spotlight for files in your home
  folder. Set `"files_in_launcher": true` to also list up to five files under plain searches.
- [Quicklinks](docs/features/quicklinks.md). Save links in `~/.1search/quicklinks.json`, with
  `{argument}` for text typed after the name, so `gh rust` opens a GitHub search. `ql` lists them,
  and `ql add <name> <link>` saves a new one.
- [Custom commands](docs/features/commands.md). Name shell commands in `~/.1search/commands.json`
  and run them by name, with named arguments. `> echo hi` runs the typed text in zsh, and Import
  Raycast Scripts turns a folder of Raycast script commands into custom commands.

## Extensions

An extension is `~/.1search/extensions/<name>.lua`, or a folder with an `init.lua`, that returns a
table with a `search` function:

```lua
return {
  keyword = "say",  -- optional: `say hello` runs only this extension
  search = function(q)
    return { { title = "Say " .. q, run = function() onesearch.exec("/usr/bin/say", { q }) end } }
  end,
}
```

Each row has a title, and can have a subtitle, an icon, a `score`, an action (`run`, `url` or
`copy`) and more actions for the ⌘K menu. A folder extension's `icon.svg` is the icon of rows that
name none. Each extension runs on its own thread, so a slow or broken one leaves the others alone.
The `onesearch` table gives extensions HTTP, JSON, `exec`, files, a per-extension store and the
clipboard. A user extension with the same name as a bundled one replaces it.

[Extension API](docs/features/extension-api.md) is the full reference, with an example for every
function. [Native API](docs/features/native-api.md) covers windows, pasting and the dictionary. For a
working example, copy `examples/extensions/stock` to `~/.1search/extensions/` and type `stock 삼성`.
