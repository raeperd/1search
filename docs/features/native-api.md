# Native API

Extensions can reach the windows, the clipboard and the dictionary of the Mac they run on.
The calls act on the app the user is working in. While the launcher is open, that app is
still the frontmost one, because the launcher is a non-activating panel.

Coordinates are points, with the origin at the top-left corner of the primary display.
This is the system the Accessibility API uses.

## Permissions

The window calls and `paste` need Accessibility permission, under System Settings > Privacy &
Security > Accessibility. Without it, the window calls return `nil`, `false` or an empty list,
and `screen()` always gives the primary display. `paste` still sets the clipboard and hides the
launcher, but macOS drops the keystroke. `screens` and `dictionary.define` need no permission.

```lua
if not onesearch.mac.trusted() then return { { title = "Allow 1search under Accessibility" } } end
```

## Windows

| Call | Returns | Example |
| --- | --- | --- |
| `onesearch.window.frontmost()` | `{ app, title, x, y, w, h }` for the focused window of the frontmost app, or `nil` | `local w = onesearch.window.frontmost()` |
| `onesearch.window.set_frame(x, y, w, h)` | moves and resizes that window; `true` when the Mac accepted both the move and the size | `onesearch.window.set_frame(s.x, s.y, s.w / 2, s.h)` |
| `onesearch.window.screen()` | usable area `{ x, y, w, h }` of the display that window is on, without the menu bar and Dock; the primary display when there is no window | `local s = onesearch.window.screen()` |
| `onesearch.window.screens()` | usable areas of every display, primary first | `for _, s in ipairs(onesearch.window.screens()) do ... end` |
| `onesearch.window.list()` | on-screen windows of regular apps, front to back: `{ { id, app, title, pid }, ... }` | `for _, w in ipairs(onesearch.window.list()) do ... end` |
| `onesearch.window.focus(id)` | brings the window's app to the front and raises the window; `true` when both worked; `false` for a window that is not on screen, such as one that is minimised | `onesearch.window.focus(w.id)` |

A window's `id` is its system window number. It stays the same while the window is open.

## Paste

`onesearch.paste(text)` does three things:

1. It hides the launcher.
2. It puts `text` on the clipboard.
3. Once the launcher has given up the keyboard, or after 1 second at the most, it presses Cmd+V in the frontmost app.

The text stays on the clipboard afterwards.

```lua
run = function() onesearch.paste("Kind regards,\nRae") end
```

Cmd+V is sent as the key where V sits on a US keyboard. On a layout that moves V, such as
Dvorak, that key sends a different shortcut.

## Dictionary

`onesearch.dictionary.define(word)` returns the plain-text definition of `word` from the
dictionaries that are turned on in the Dictionary app. It returns `nil` when no dictionary has the word.

```lua
local text = onesearch.dictionary.define("serendipity")
```
