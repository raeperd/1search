# Extension API

An extension is a Lua file, `~/.1search/extensions/<name>.lua`, or a folder
`~/.1search/extensions/<name>/` with an `init.lua`. 1search loads it at start and reloads it when
it changes. Each extension runs on its own thread with its own Lua state, so a slow or broken one
leaves the others alone. `require` finds modules in the extension's folder.

Extensions in the repo folder `app/extensions/` ship inside the app and load from
`1search.app/Contents/Resources/extensions`. A user extension with the same file or folder name
replaces the bundled one.

## The returned table

```lua
return {
  keyword = "sys",                -- optional
  fallback = true,                -- optional
  query = function(q) end,        -- optional
  search = function(q, ctx)       -- needs `search` or `query`, or both
    return { { title = "...", subtitle = "...", icon = "icon.svg", run = function() end } }
  end,
}
```

### keyword

With a keyword, typing `sys sleep` runs only this extension and passes it `sleep`. Without a
keyword typed, every extension runs for every non-empty search, the ones with a keyword too;
[`ctx.keyword`](#search) tells the two apart.

```lua
return { keyword = "gh", search = function(q) return { { title = "Open " .. q, url = "https://github.com/" .. q } } end }
```

### fallback

`fallback = true` puts the extension's rows below every other source's rows, whatever their
score, for "search the web for …" style rows.

```lua
return {
  fallback = true,
  search = function(q) return { { title = "Search Google for " .. q, url = "https://google.com/search?q=" .. onesearch.url.encode(q) } } end,
}
```

### query

`query(q)` runs before any search and may return a new query for every extension. Return nil to
leave it alone. Keywords are looked for in the rewritten query. Every query hook is called and
waited for on each keystroke, so add one only to rewrite the query; to learn whether the keyword
was typed, read [`ctx.keyword`](#search).

```lua
return { query = function(q) if q == "삼전" then return "삼성전자" end end }
```

### search

`search(q, ctx)` returns a list of rows. Loading, a search and a query hook each get 5 seconds.

| `ctx` field | Meaning |
| --- | --- |
| `ctx.cancelled()` | True once a newer search starts; a cancelled search's rows are thrown away. |
| `ctx.keyword` | True when the extension's keyword was typed, alone or before the text, so `q` is the text after it. False on a plain search, where `q` is the whole query. |

```lua
return {
  search = function(q, ctx)
    local rows = {}
    for i = 1, 100 do
      if ctx.cancelled() then return {} end
      rows[#rows + 1] = { title = q .. " " .. i }
    end
    return rows
  end,
}
```

An extension that answers any text after its keyword, and a plain search only from three
characters on:

```lua
local names = { "alpha", "beta", "gamma" }
return {
  keyword = "greek",
  search = function(q, ctx)
    local rows = {}
    for _, name in ipairs(names) do
      if name:find(q, 1, true) and (ctx.keyword or utf8.len(q) >= 3) then rows[#rows + 1] = { title = name } end
    end
    return rows
  end,
}
```

## Rows

| Field      | Meaning                                                             |
| ---------- | ------------------------------------------------------------------- |
| `title`    | Required.                                                           |
| `subtitle` | The smaller second line.                                            |
| `icon`     | An image file, relative to the extension's folder; a folder extension's `icon.svg` when unset. |
| `run`      | A function Enter calls.                                             |
| `url`      | A URL Enter opens.                                                  |
| `copy`     | Text Enter copies.                                                  |
| `actions`  | More things to do with the row: a list of `{ title, run/url/copy }`. |
| `score`    | Where the row ranks in the list, highest first; 50 when missing.    |
| `section`  | A heading to list the row under, on an empty or keyword search; see [sections.md](sections.md). |

Enter does the first of `run`, `url` and `copy` the row has; with none it copies the title. Then
the launcher hides.

`run` is called on the extension's own thread, in the same Lua state as the search that returned
it, so it can use the search's local variables. It gets 30 seconds, and typing does not cancel
it. An error shows in the status line as `Error in <name>: ...`, where the name is the file or
folder name, such as `say.lua`.

```lua
return {
  keyword = "say",
  search = function(q)
    return { { title = "Say " .. q, run = function() onesearch.exec("/usr/bin/say", { q }) end } }
  end,
}
```

Each entry in `actions` picks from its own `run`, `url` and `copy` the same way. The control
command `action <n>` performs the n-th action of the selected row, counting from 1; the ⌘K menu
is built on it.

```lua
local path = os.getenv("HOME") .. "/notes.txt"
return {
  keyword = "notes",
  search = function(q)
    return { {
      title = "notes.txt",
      run = function() onesearch.open(path) end,
      actions = {
        { title = "Show in Finder", run = function() onesearch.exec("/usr/bin/open", { "-R", path }) end },
        { title = "Copy Path", copy = path },
      },
    } }
  end,
}
```

Every source's rows go into one list sorted by `score`; equal scores keep the order they
arrived in. A name match scored with [`onesearch.match`](#onesearchmatchquery-name-words) ranks
next to applications that match as well. [ranking.md](ranking.md) has the full scale.

The snippets below are parts of a `search` function or a `run` callback, where `q` is the query.

## onesearch

### onesearch.http.get(url)

Fetches the URL and returns the body and the status code; a 404 is a status, not an error. A
network error raises. It stops at the calling search's or `run`'s deadline.

```lua
local body, status = onesearch.http.get("https://api.github.com/users/" .. onesearch.url.encode(q))
```

### onesearch.json.decode(text)

Turns JSON text into Lua tables. A JSON `null` becomes a userdata placeholder, not `nil`,
so it is truthy.

```lua
local user = onesearch.json.decode(body)
return { { title = user.name } }
```

### onesearch.json.encode(value)

Turns a Lua value into JSON text, indented two spaces with the keys of every object sorted, so a
file written again keeps its lines in place. A table with a first element becomes an array of its
elements and loses any other key. An empty table becomes an array too, so an empty object read by
`decode` is written back as `[]`. Any other table becomes an object, and its keys must be strings.
The placeholder `decode` gives for `null` goes back to `null`. A value JSON cannot hold, such as a
function, raises.

```lua
local path = onesearch.dir .. "/links.json"
local links = onesearch.json.decode(onesearch.fs.read(path) or "[]")
table.insert(links, { name = q, pinned = true })
onesearch.fs.write(path, onesearch.json.encode(links) .. "\n")
```

### onesearch.url.encode(text)

Percent-encodes text for a URL.

```lua
local url = "https://duckduckgo.com/?q=" .. onesearch.url.encode("1search lua")
```

### onesearch.sleep(ms)

Waits, and returns false when the search was cancelled meanwhile.

```lua
if not onesearch.sleep(200) then return {} end  -- debounce
```

### onesearch.exec(program, args)

Runs the program directly, without a shell, and returns stdout, the exit status and stderr. The
exit status is nil when a signal ended the program. The program is stopped at the call's deadline.

```lua
local out, status, err = onesearch.exec("/usr/bin/mdfind", { "-name", q })
if status ~= 0 then error(err) end
```

### onesearch.open(target)

Opens a file, an application or a URL, as the `open` command does. A `onesearch://` link goes to
the running launcher itself, as a [deeplink](deeplinks.md) would.

```lua
onesearch.open("/System/Applications/Calculator.app")
onesearch.open("https://example.com")
```

### onesearch.dir

The 1search data folder: `~/.1search`, or the folder named by `NATIVECAST_DATA_DIR`.

```lua
local links = onesearch.fs.read(onesearch.dir .. "/quicklinks.json")
```

### onesearch.config

The [config file](config.md) as 1search last loaded it: `onesearch.config.<key>` is that key's
value now, or nil when the file does not have it. 1search finds the file, loads it again when it
changes, and treats a missing file or one that is not valid JSON as an empty one, so an
extension only supplies the default for its own key. Values come as `onesearch.json.decode`
gives them. Read a key by its name: the table holds no keys of its own, so `pairs` lists nothing.
It is read-only: setting a key raises an error.

```lua
local tone = onesearch.config.skin_tone or "medium"
```

### onesearch.fs.read(path), fs.list(dir, order), fs.write(path, text), fs.append(path, text)

A leading `~` is the home folder. `read` returns the text, or nil when the file is missing.
`list` returns the entry names sorted by name, or an empty table when the folder is missing. With
`"newest"` as `order`, the entry modified last comes first instead. `write` replaces the file;
`append` adds to its end. Both create missing folders.

```lua
local todo = onesearch.fs.read("~/todo.txt") or ""
for _, name in ipairs(onesearch.fs.list("~/Desktop")) do print(name) end
local latest = onesearch.fs.list("~/Downloads", "newest")[1]
onesearch.fs.append("~/todo.txt", q .. "\n")
```

### onesearch.store.get(key), store.set(key, value)

Keeps values between runs in `<onesearch.dir>/data/<extension>.json`, one file per extension.
Values are anything JSON can hold. Setting nil removes the key.

```lua
local count = (onesearch.store.get("count") or 0) + 1
onesearch.store.set("count", count)
```

### onesearch.clipboard.read(), clipboard.write(text)

Reads or replaces the text on the clipboard.

```lua
onesearch.clipboard.write(onesearch.clipboard.read():upper())
```

For the clipboard history, see [clipboard.md](clipboard.md).

### onesearch.match(query, name, words)

Scores `query` against `name` and an optional list of extra search words, on the scale
applications use, ignoring case: 100 for the whole name, 80 for the start of the name, 60 for the
start of a word in the name, 55 for the start of an extra word, 50 for the initials of the name's
words, 40 for anywhere in the name. Returns nil when nothing matches. Words and Hangul initials
work as they do for applications; [ranking.md](ranking.md#what-scores-mean) has the rules.

```lua
local score = onesearch.match(q, "Bluetooth", { "headphones", "airpods" })
if score then
  return { { title = "Bluetooth", score = score } }
end
```

### onesearch.search(text)

Replaces the launcher's search text with `text` and runs that search, keeping the launcher open.
Call it from a row's `run` or an action's `run`; the launcher shows again after Enter hid it.

```lua
return { { title = "Search Files for " .. q, run = function() onesearch.search("file " .. q) end } }
```

### onesearch.extensions()

The names of the loaded extensions, as folder or file names: `{ "calculator", "stock.lua" }`. An
extension turned off with the config's `disabled` list is not among them.

```lua
local loaded = {}
for _, name in ipairs(onesearch.extensions()) do loaded[name] = true end
```

### onesearch.confirm(message)

Shows a dialog and returns true when the user clicks OK. Use it before something that cannot be
undone.

```lua
return { {
  title = "Empty Trash",
  run = function()
    if onesearch.confirm("Empty the Trash?") then
      onesearch.exec("/usr/bin/osascript", { "-e", 'tell app "Finder" to empty trash' })
    end
  end,
} }
```

Under the test harness (`NATIVECAST_CONTROL` set) no dialog shows: the answer is true when
`NATIVECAST_CONFIRM` is `yes`.

### onesearch.notes.open(name), notes.list(), notes.path(name)

`open` opens the [notes window](notes.md) on the note of that name, or on a new note when the name
is empty. `list` returns every note's name, most recently edited first. `path` returns the note's
file, whether or not it exists yet, or nil when the text names no note. `open` and `path` read a
name the same way, so `a/b` is the note `a-b` to both.

```lua
return { { title = "Open Groceries", run = function() onesearch.notes.open("groceries") end } }
local latest = onesearch.notes.list()[1]
onesearch.fs.append(onesearch.notes.path("inbox"), q .. "\n")
```

### Native macOS functions

`onesearch.window`, `onesearch.paste`, `onesearch.dictionary` and `onesearch.mac` are described
in [native-api.md](native-api.md). `onesearch.menu` is in [menu.md](menu.md), and the clipboard
history calls are in [clipboard.md](clipboard.md).
