# 1search

A minimal launcher for macOS. Bring your own features.

- One Rust process of about 2,900 lines
- Most features are Lua files you can read and change
- Save a `.lua` file in `~/.1search/extensions/` and it loads at once
- Settings are one JSON file, `~/.1search/config.json`

## Features

- Open apps
- Calculate, and convert units, currencies and time zones
- Search emoji, clipboard history and files
- Open System Settings panes, lock the screen and uninstall apps
- Open a web address in the browser

## Building

- Needs macOS on Apple silicon, Rust and the Xcode command line tools
- Release: bump `version` in `app/Cargo.toml` and push the tag `v<version>`
- The [Release workflow](.github/workflows/release.yml) signs with Developer ID when its secrets are set, and ad hoc otherwise

```sh
scripts/package.sh              # builds dist/1search.app and dist/1search.dmg
open dist/1search.app           # then press Control+Option+Space
scripts/test-e2e.sh             # end-to-end tests against the real app
scripts/verify-hotkey-focus.sh  # the real shortcut and Korean IME, on an unlocked screen
```

## Extensions

- A file `~/.1search/extensions/<name>.lua`, or a folder with `init.lua`, returning a table with `search`
- The `onesearch` table gives HTTP, JSON, `exec`, files, a store and the clipboard
- Example: copy `examples/extensions/stock` to `~/.1search/extensions/` and type `stock 삼성`

```lua
return {
  keyword = "say",  -- optional: `say hello` runs only this extension
  search = function(q)
    return { { title = "Say " .. q, run = function() onesearch.exec("/usr/bin/say", { q }) end } }
  end,
}
```
