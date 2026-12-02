# Uninstall an app

Dragging an app to the Trash leaves its support files in your Library folder. `uninstall <text>`
finds them and moves them to the Trash along with the app. Nothing is deleted permanently: if a
file was the wrong one, drag it back out of the Trash.

- `uninstall <text>` lists up to 8 installed apps whose name contains the text, or whose words'
  initials start with it, ignoring case, from `/Applications`, `~/Applications` and every folder in
  `app_dirs` in `~/.1search/config.json`.
  Each row is titled `Uninstall <App>` and subtitled with the number of leftover items, such as
  `4 leftover items`. Sizes are left out: measuring a large container can take longer than a search
  may.
- Apps that live under `/System` are never listed, including the ones `/Applications` only links to,
  such as Safari.
- Without the keyword the extension lists nothing.
- Enter shows a dialog with the app name, the number of items and every path. Only on OK does it
  quit the app if it is running, then move the leftovers to the Trash, and the app last, so after a
  failure the app is still there and you can run it again.

## How leftovers are found

The extension looks only one level deep in these folders of `~/Library`: Application Support,
Caches, Preferences, Logs, Saved Application State, HTTPStorages, WebKit, Containers, Group
Containers, Application Scripts and Cookies. Nothing else is touched: not your home folder, not
your documents, not `~/Library/Keychains`.

A file or folder belongs to the app when:

1. **Its name is the bundle identifier or lies inside it.** For `com.apple.iBooksX`, that is
   `com.apple.iBooksX` itself, or a name that continues with `.` or `-`, such as
   `com.apple.iBooksX.CacheDelete` or `com.apple.iBooksX.plist`. `com.apple.iBooksXtra` does not
   belong to it, and a vendor folder such as `com.apple` never does. When another installed app has
   a longer identifier that also claims the name, it belongs to that app: `dev.zed.Zed-Preview`
   goes with Zed Preview, not Zed.
2. **In Group Containers, the same rule applies** after removing a ten-character team prefix such as
   `ABCDE12345.` and a `group.` prefix.
3. **Its name is the app's name**, exactly and ignoring case, only in Application Support, Caches and
   Logs. The name needs at least 3 characters, cannot be a standard Library folder name such as
   `Caches`, and cannot be shared with another installed app. `Fake Reader` never belongs to `Fake`.

## Settings

`library_dir` in `~/.1search/config.json` replaces `~/Library` as the folder searched for
leftovers. The tests use it, with `app_dirs`, to work on a fake app in a temporary folder.

The extension lives in `app/extensions/uninstall/init.lua` and ships with the app. It moves files
with the system's `/usr/bin/trash`.
