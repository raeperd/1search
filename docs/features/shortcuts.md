# Apple Shortcuts

The shortcuts you made in Apple's Shortcuts app show up as launcher results. Enter runs one.

- Type two or more characters and up to 8 shortcuts whose name matches are listed, each subtitled
  `Shortcut`. Names that start with the text come first, then names with a word that starts with
  it, then names whose words' initials start with it, then names that contain it anywhere. Case is
  ignored.
- `shortcut` lists every shortcut. `shortcut <text>` filters them the same way.
- Enter runs the shortcut with `shortcuts run <name>`.

The extension reads the library with `/usr/bin/shortcuts list` and keeps it for 30 seconds, so a new
or renamed shortcut appears within half a minute. To create or edit a shortcut, use the Shortcuts
app.

The extension lives in `app/extensions/shortcuts/init.lua` and ships with the app.
