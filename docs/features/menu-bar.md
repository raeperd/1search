# Menu bar

1search shows `1S` in the menu bar. Its menu:

| Item               | Does                                                                 |
| ------------------ | -------------------------------------------------------------------- |
| Open 1search       | Shows the launcher                                                   |
| Clipboard History  | Shows the launcher with `clip ` typed, the clipboard history list    |
| Settings…          | Opens the [settings window](config.md#settings-window), as Command-, does |
| Check for Updates… | Opens the releases page on GitHub                                    |
| Quit 1search       | Quits                                                                |

Set `"menu_bar": false` in the config file to remove the item; the hotkeys and
Command-, still work without it. The change applies as soon as the file is saved.

Tests pick an item with the `menubar <id>` control command (`open`, `clipboard`,
`settings`, `updates`), which runs the same handler as the menu.
