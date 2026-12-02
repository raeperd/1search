# Fallbacks

Below every ordinary search, the bundled `fallbacks` extension offers rows that hand the typed text
to another extension:

| Fallback          | Row                       | Searches       | Shown when                              |
| ----------------- | ------------------------- | -------------- | --------------------------------------- |
| Search Files      | `Search Files for "<text>"` | `file <text>`  | the `files` extension is loaded         |
| Define Word       | `Define "<text>"`          | `define <text>` | `dictionary` is loaded, and the text is one word |
| Run Shell Command | `Run "<text>" in Shell`    | `> <text>`     | `commands` is loaded                    |

Enter on a fallback row keeps the launcher open and replaces the search text with the new search,
so the files, the definition or the shell command row show next.

The extension is a `fallback = true` extension, so its rows sit below every other row. They score 1:
below the quicklinks found by name, above a quicklink's `Search … for "…"` row. They do not show
on an empty search or after a keyword, since then the extension does not run.

## Choosing and ordering them

The config's `fallbacks` list names the fallbacks to show, in order. Without it, all three show in
the order above.

```json
{ "fallbacks": ["Run Shell Command", "Search Files"] }
```

Turning an extension off with [`disabled`](disabled-extensions.md) also hides its fallback, because
the row shows only while that extension is loaded.

Tests: `app/tests/fallbacks.rs`.
