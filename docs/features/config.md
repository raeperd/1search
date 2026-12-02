# Config file

1search reads its settings from `~/.1search/config.json`, or from the file the
`NATIVECAST_CONFIG_FILE` environment variable names. When only `NATIVECAST_DATA_DIR` is set, the
file is `config.json` in that folder, with the rest of the data. The file is optional: a
missing file, a missing field, or a file that is not valid JSON means the defaults.

```json
{
  "hotkey": "ctrl+alt+space",
  "theme": "dark"
}
```

The launcher reads these fields:

| Field    | Default            | Meaning                                                        |
| -------- | ------------------ | -------------------------------------------------------------- |
| `hotkey` | `"ctrl+alt+space"` | The global shortcut that shows and hides the launcher; see [Keys](keys.md). |
| `theme`  | `"dark"`           | `"dark"`, `"light"`, or `"system"` to follow macOS appearance. |
| `app_dirs` | `[]`             | More folders or single `.app` bundles to find apps in; see [Applications](apps.md). The [uninstaller](uninstall.md) looks there too. |
| `aliases` | `{}`              | A short name per app, such as `{ "Visual Studio Code": "vs" }`; see [Applications](apps.md). |
| `hidden` | `[]`               | App names never listed; see [Applications](apps.md). |
| `favorites` | `[]`            | App names listed first, in order, on an empty search; see [Sections](sections.md). |
| `hotkeys`| `{}`               | Shortcuts that open a search or run its top row; see [Keys](keys.md#shortcuts-for-searches). |
| `size`   | `"default"`        | `"large"` draws the window and its text 10% larger, `"larger"` 20%. |
| `keep_query_seconds` | `0`    | Reopening within this many seconds keeps the last search and its results; `0` always opens on an empty search. |
| `snippet_expansion` | `false` | Typing a snippet's keyword in any app replaces it; see [Snippet expansion](snippets-expansion.md). |
| `menu_bar` | `true`           | Whether 1search has a [menu bar](menu-bar.md) item. |
| `disabled` | `[]`           | Extensions that are not loaded; see [Turning extensions off](disabled-extensions.md). |
| `window_mode` | `"expanded"`  | `"compact"` opens the launcher as just its search field, growing to the full list once there is text or you press Down. |
| `launch_at_login` | `false`  | `true` writes a LaunchAgent, `~/Library/LaunchAgents/dev.1search.app.plist`, that starts this copy of 1search at login; `false` removes it. Nothing is loaded now, so it takes effect at the next login. The file is brought in line at every start too. |
| `drag_to_move` | `false`     | `true` lets you drag the launcher by its search bar, around the field. It then opens where you left it, kept in `position.json` next to the config file, until no display shows that spot; then it is forgotten and the launcher opens centred again. |
| `clipboard_history` | `true` | `false` stops recording copies; see [Clipboard history](clipboard.md). |

The bundled extensions read these keys from the same file, each time they use one, through
[`onesearch.config`](extension-api.md#onesearchconfig):

| Key | Default | Read by |
| --- | --- | --- |
| `files_in_launcher` | `false` | [File search](files.md): `true` also lists files in ordinary searches. |
| `fallbacks` | `["Search Files", "Define Word", "Run Shell Command"]` | [Fallbacks](fallbacks.md): which fallback rows show, in order. |
| `backup_dir` | `~/Desktop` | [1search commands](app-commands.md): where Export Backup writes. |
| `rates_url` | `"https://open.er-api.com/v6/latest/USD"` | [Calculator](calculator.md): where exchange rates come from. |
| `number_format` | `"1,234.56"` | [Calculator](calculator.md): `"1.234,56"` swaps the decimal mark and the group separator. |
| `skin_tone` | none | [Emoji](emoji.md): `"light"` … `"dark"`, the tone for emoji that take one. |
| `library_dir` | `~/Library` | [Uninstall an app](uninstall.md): where leftovers are looked for. |
| `raycast_scripts_dir` | none | [Custom commands](commands.md#import-raycast-scripts): the folder Import Raycast Scripts reads. |
| `window_gap` | `0` | [Window management](windows.md): points kept between windows and the screen's border. |
| `window_cycling` | `"none"` | [Window management](windows.md): `"sizes"` or `"displays"`. |
| `window_sizes` | `[]` | [Window management](windows.md): custom sizes, each a command of its own name. |

Changes apply as soon as the file is saved, without a restart: the launcher
registers the new hotkey and releases the old one, and the next frame draws the
new theme. A new `size` applies the next time the launcher opens, so the window
and its text always grow together. A hotkey that cannot be registered, because it does not parse or
another app holds it, shows an error in the status bar and leaves the launcher
without a hotkey until the file is fixed; the menu bar item still opens it.

Hotkeys are written as modifiers and a key joined by `+`, such as
`cmd+shift+space` or `ctrl+alt+k`.

## Settings window

Command-, and the menu bar's Settings… open a window with most of the launcher's
fields as controls: a text field for the hotkey (saved on Return), a choice for the theme
and size, a choice for the window mode, a number field for `keep_query_seconds`
and switches for `menu_bar`, `snippet_expansion`, `launch_at_login` and `drag_to_move`. Each change is written to
the file at once and applies through the same reload as an edit by hand. Below
them, each list setting (`favorites`, `hidden`, `app_dirs`, `aliases`, `hotkeys`
and `disabled`) shows its entries with a Remove button and an add row; a map
such as `aliases` takes a key and a value. Then every extension, loaded or
turned off, has a switch that takes its name off or puts it on `disabled`. Open
Config File opens the file itself in the default text editor. The `settings`
control command opens the window, and `set <field> <value>` changes a field
through the same path the controls use, with the value as JSON or a plain string
(`set theme light`, `set menu_bar false`). `add <field> <entry>` and `remove
<field> <entry>` do what a list's add row and Remove button do; a map's value
follows the key after a tab.

## First run

When 1search starts and finds no config file, it writes one with the defaults
and opens the settings window on a Welcome section: the hotkey, the
launch-at-login switch, and the permissions list. The permissions list shows
whether Accessibility is granted, with a button that opens its pane in System
Settings, and what needs it: pasting, window commands and snippet expansion. It
stays at the bottom of the settings window afterwards. Under the test harness
(`NATIVECAST_CONTROL`) a missing file only means the defaults, unless
`NATIVECAST_FIRST_RUN` is set.

## Adding a setting

Settings live in `app/src/config.rs` as fields of the `Config` struct. To add
one, add the field with its default in `Config::default`, and read it anywhere
with `config::current().field`. `config::current()` always returns the latest
loaded file, so a value read at the time it is used follows edits to the file.
A module that must act when the file changes, rather than read it on use, goes
through `config::watch`.

A setting that only an extension reads needs no field: the extension reads its key with
`onesearch.config.<key>` and supplies its own default. `config::raw()` is the file as written,
which that table shows.
