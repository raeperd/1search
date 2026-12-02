# Keys

Keys in the search field:

| Key                    | Does                                                                     |
| ---------------------- | ------------------------------------------------------------------------ |
| Down, Control-N        | Select the next row                                                      |
| Up, Control-P          | Select the previous row                                                  |
| Return                 | Perform the selected row's action and close                              |
| Escape                 | Clear the search; with an empty search, close                            |
| Command-1 … Command-9  | With an empty search, perform the 1st … 9th row's action                 |
| Command-,              | Open the [config file](config.md) in the default text editor, and close  |

Command-, writes the file with the default settings first when it does not
exist yet, so there is always something to edit. The editor is the one macOS
opens plain text with (`open -t`), TextEdit unless you changed it.

Tests press these keys with the `key <name>` control command, such as
`key ctrl+n`, `key cmd+2` or `key escape`. It goes through the same handler
the field uses.
