# 1search

An open-source macOS launcher. Press a global shortcut, type, and installed extensions return results to one list.

An extension is a Lua file dropped into a folder. The launcher loads it while running and reloads it on save, so you can ask an AI agent to write one and use it right away.

Nothing is usable yet. The launcher is one Rust process: the UI is built with [Rune](https://github.com/anomalyco/rune), and extensions run in embedded Lua 5.4.

## Running

Needs macOS on Apple silicon, Rust, and the Xcode command line tools.

```sh
scripts/test-e2e.sh       # real app + real extension files
scripts/package.sh        # dist/1search.app and dist/1search.dmg
open dist/1search.app  # 1S appears in the menu bar
```

Press Control+Option+Space or use the menu bar item, type part of an application name, and press Enter to open it. The app in front stays in front while the launcher is open, and gets the keyboard back when it closes. Applications come from `/Applications`, `/System/Applications`, and `~/Applications`. Better name matches come first, and applications you open often move up; the counts are kept in `~/.1search/usage.json`. The window opens on an empty search that lists the applications you opened most.

## Extensions

An extension is `~/.1search/extensions/<name>.lua`, or a folder with `init.lua`. It returns a table:

```lua
return {
  keyword = "stock",                         -- optional: `stock 삼성` runs only this extension
  query = function(q) end,                   -- optional: return a new query for every extension
  fallback = true,                           -- optional: rows go below every other source's
  search = function(q, ctx)                  -- returns results; ctx.cancelled() turns true on the next keystroke
    return { { title = "...", subtitle = "...", url = "...", copy = "...", icon = "icon.svg",
               score = onesearch.match(q, "..."),  -- optional: rank in the one sorted list; 50 when missing
               run = function() end,         -- optional: Enter calls it, with 30 seconds to finish
               actions = { { title = "Show in Finder", run = function() end } } } }  -- optional: more actions
  end,
}
```

Enter calls `run`, or opens `url`, or copies `copy`, or the title; each of `actions` does the same with its own `run`, `url` or `copy`. `icon` is an image file relative to the extension. Rows from every source share one list sorted by `score`, highest first; see [docs/features/ranking.md](docs/features/ranking.md). Extensions can call `onesearch.match(query, name, words)` (the score applications give a name match, or nil), `onesearch.search(text)` (searches `text` with the launcher kept open), `onesearch.extensions()` (the loaded extensions' names), `onesearch.http.get(url)` (returns body and status), `onesearch.json.decode`, `onesearch.url.encode`, and `onesearch.sleep(ms)` (false when cancelled), `onesearch.exec(program, { args })` (runs the program without a shell; returns stdout, exit status and stderr), `onesearch.open(target)` (a file, an application or a URL, as `open` does), `onesearch.fs.read(path)` (the text, or nil when missing; `~` is the home folder), `onesearch.fs.list(dir)` (entry names), `onesearch.fs.write(path, text)` and `onesearch.fs.append(path, text)` (creating missing folders), `onesearch.store.get(key)` and `onesearch.store.set(key, value)` (kept in `~/.1search/data/<extension>.json`), `onesearch.clipboard.read()` and `onesearch.clipboard.write(text)`, and `onesearch.confirm(message)` (a dialog; true when confirmed). `onesearch.dir` is the 1search data folder, `~/.1search`. Loading, a search, and a query hook each get 5 seconds. Extensions in `app/extensions/` ship inside the app and load from its `Resources/extensions` folder; a user extension with the same file name replaces one. The full reference with an example per function is [docs/features/extension-api.md](docs/features/extension-api.md). Windows, paste and the dictionary are in [docs/features/native-api.md](docs/features/native-api.md). See `examples/extensions/stock`: copy the folder to `~/.1search/extensions/` and type `stock 삼성`.

`scripts/verify-hotkey-focus.sh` covers the checks the test suite cannot reach: the real shortcut and Korean IME typing. Run it on an unlocked screen.
