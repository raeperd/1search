# Ranking

Every source answers into one list: applications and every extension that runs for the search.
The list is sorted by each row's score, highest first, and stays sorted while rows arrive. A slow
extension's rows are slotted into place when they arrive; they are not added to the end.

## Order

- Higher scores come first.
- Rows with equal scores keep the order they arrived in, which for one extension's rows is the
  order it returned them in.
- Rows from a `fallback = true` extension come after every other row, whatever their score. Among
  themselves they are sorted by score too.

## Selection

The top row stays selected while rows arrive, so Enter opens the best match so far. Once you move
the selection down, or open a row's ⌘K menu, the selection stays on that row as rows are inserted
above it.

## What scores mean

Name matches share one scale, so an application and an extension row that match equally well rank
together:

| Score | Match                                                                     |
| ----- | ------------------------------------------------------------------------- |
| 100   | The whole name                                                            |
| 80    | The start of the name                                                     |
| 60    | The start of a word in the name                                           |
| 55    | The start of one of the row's extra search words                          |
| 50    | The initials of the name's words; a row that sets no score                |
| 40    | Anywhere in the name                                                      |
| 20    | The letters in order (applications only)                                  |

Applications also match their alias and bundle identifier, and add a usage bonus: up to 30 for
recent opens and up to 50 for having been picked after typing this text. [apps.md](apps.md) has the
details. An often-used app can therefore rank above a better name match, and above the direct
answers below. On an empty search only suggested applications are listed, in their own order.

A word starts after any character that is not a letter, a digit or an apostrophe, and at a change
from lower to upper case, so `time` matches `QuickTime` at 60. The text may run on past that word:
`aird` matches `Toggle AirDrop` at 60. A Hangul name is also matched by its initial consonants, on
the same tiers: `ㅋㅋㅇ` is the start of `카카오톡`. Applications and `onesearch.match` share these
rules; `onesearch.match` leaves out only the last tier, the letters in order.

Bundled extensions place rows that are not name matches around that scale:

- 150: a direct answer to the typed text, above every plain name match: the calculator's result
  and Open in Browser.
- 30: file search results in an ordinary search when `files_in_launcher` is on, so files sit below
  named entries; a menu command that matches only through a menu above it; with the keyword, text
  found only in a snippet's body; text found only inside an emoji keyword.
- 0: a quicklink's `Search … for "…"` row, below the quicklinks found by name (all quicklinks rows
  are fallback rows).

## In an extension

A row sets `score = <number>`. `onesearch.match(query, name, words)` returns the score of the table
above for a name and an optional list of extra search words, or nil when nothing matches, so an
extension can rank its rows the way applications are ranked:

```lua
search = function(q)
  local rows = {}
  for _, item in ipairs(items) do
    local score = onesearch.match(q, item.name, item.keywords)
    if score then
      rows[#rows + 1] = { title = item.name, score = score }
    end
  end
  return rows
end
```

An extension that shows only its best few rows sorts by score before cutting the list. Lua's
`table.sort` is not stable, so the bundled extensions break ties by the item's position.
