# Search menu bar items

Type `menu` and some text to list the menu commands of the app you were working in. A command is
listed when its path, such as `File > Export As > PDF…`, contains the text. Case does not matter.
Enter clicks the selected command. Without the keyword nothing is listed.

Each row's title is the command's name. Its subtitle is the full path, followed by the keyboard
shortcut when the command has one. Commands whose own name matches the text come first, and ones
that match only through a menu above them come after.

The extension ships in `app/extensions/menu`.

## Good to know

- 1search reads the menus once for each search, from the app that is frontmost while the launcher
  is open.
- It lists only commands you could click. Disabled items, separators and the Apple menu are left
  out.
- 1search never opens a menu to read it. Some apps build a submenu only when it opens, so those
  commands can be missing.
- It needs Accessibility permission. Without it, nothing is listed.

## Lua API

The extension is built on two calls, which other extensions can use as well:

- `onesearch.menu.items()` returns `{ { path = "File > Export As > PDF…", shortcut = "⇧⌘E", id = <opaque> }, ... }`.
  `shortcut` is `nil` when the command has none.
- `onesearch.menu.press(id)` clicks that command. It returns `true` when the app took the click.

```lua
for _, item in ipairs(onesearch.menu.items()) do
  if item.path == "Edit > Select All" then onesearch.menu.press(item.id) end
end
```
