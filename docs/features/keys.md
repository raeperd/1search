# Keys

Keys in the search field:

| Key                    | Does                                                                     |
| ---------------------- | ------------------------------------------------------------------------ |
| Down, Control-N        | Select the next row                                                      |
| Up, Control-P          | Select the previous row                                                  |
| Return                 | Perform the selected row's action and close                              |
| Escape                 | Clear the search; with an empty search, close                            |
| Command-1 … Command-9  | With an empty search, perform the 1st … 9th row's action                 |
| Command-K              | Open the action menu of the selected row, when it has actions            |
| Command-Return         | Perform the selected row's first action and close                        |
| Command-,              | Open the [settings window](config.md#settings-window), and close         |

The settings window's Open Config File button writes the file with the default
settings first when it does not exist yet, then opens it in the editor macOS
opens plain text with (`open -t`), TextEdit unless you changed it.

## Action menu

A row an extension gives `actions` shows a `⌘K Actions` hint in the status bar
while it is selected. Command-K opens a small list of the action titles over the
results. In it, Down/Control-N and Up/Control-P move, Return performs the action
and closes the launcher, and Escape closes only the menu. Typing a new search
also closes it.

Tests press these keys with the `key <name>` control command, such as
`key ctrl+n`, `key cmd+2` or `key escape`. It goes through the same handler
the field uses.

## Shortcuts for searches

The `hotkeys` map in the [config file](config.md) gives a search its own global
shortcut, from an accelerator to the text to search:

```json
{ "hotkeys": { "cmd+shift+v": "clip ", "ctrl+alt+e": "emoji " } }
```

Pressing one shows the launcher with that text typed and searched. A keyword
followed by a space opens that extension's list, so this gives an extension's
command its own shortcut. Pressing it again while the launcher still shows that
same text hides it. Changes to the map apply as soon as the file is saved. The
`hotkey <accelerator>` control command runs the same handler as the shortcut.

A value can also be `{ "run": "<search>" }`: pressing that shortcut runs the
search in the background and performs its top row, as Return on the first row
would, without showing the launcher. A search with no rows does nothing. This
gives a window command, a system action or any extension row its own shortcut:

```json
{ "hotkeys": { "ctrl+alt+left": { "run": "left half" } } }
```

In the settings window's Hotkeys rows, type `run: left half` as the value for
this form.

## Double-tapping a modifier

The launcher hotkey can be a double tap of one modifier key on its own. To set one, put one of
these in the `hotkey` field of the [config file](config.md):

```json
{ "hotkey": "double:cmd" }
```

The other choices are `"double:option"`, `"double:control"` and `"double:shift"`. Either the left
or the right key works.

A tap means pressing that modifier with no other key, and letting go within 250 ms. Two taps make
a double tap when the second one starts within 300 ms after the first one ends. A double tap shows
the launcher, or hides it if it is already open. Holding the key, clicking, or pressing another key or
another modifier between the taps, cancels the taps counted so far.

1search watches modifier keys through the same listen-only event tap that
[snippet expansion](snippets-expansion.md) uses. That tap needs Input Monitoring permission.
