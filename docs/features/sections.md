# Sections

On an empty search, and on a keyword search, rows can be grouped under small headings.

- With nothing typed, applications are listed under **Favorites** (the config's `favorites`) and
  **Suggestions** (apps you open often, or installed in the last few minutes).
- An extension sets `section = "<name>"` on a row to list it under that heading. A keyword search
  runs only that extension, so its sections show.
- A typed search without a keyword is one flat list ranked by score: sections are dropped and no
  heading shows.

Rows without a section come first. A section's rows stay together, sorted by score, and sections
are listed in the order they first appear. A heading
sits above the first row of its section; it is not selectable, so the arrow keys and ⌘1–⌘9 skip
it.

```lua
return {
  keyword = "todo",
  search = function(q)
    return {
      { title = "Write the report", section = "Today" },
      { title = "Book flights", section = "Later" },
      { title = "Reply to Kim", section = "Today" },
    }
  end,
}
```

`todo ` lists Today with its two rows, then Later.

The control command `snapshot` prints each row's `section`.

Tests: `app/tests/sections.rs`.
