# System Actions

Type part of an action's name and 1search lists it with the subtitle **System Action**. Press Enter
to run it. A name that starts with what you typed comes first, then names or extra words with a word
that starts with it, then names whose words' initials start with it (`sd` for Shut Down and Sleep
Displays), then names that contain it anywhere, up to six rows. Two characters are the minimum.

| Group | Actions |
| --- | --- |
| Session | Lock Screen · Sleep · Sleep Displays · Restart · Shut Down · Log Out · Show Screen Saver |
| Media | Play / Pause · Next Track · Previous Track |
| Volume | Toggle Mute · Turn Volume Up · Turn Volume Down · Set Volume to 0% · 25% · 50% · 75% · 100% |
| Desktop | Toggle System Appearance · Hide All Apps Except Frontmost · Unhide All Hidden Apps · Quit All Applications |
| Files | Open Trash · Empty Trash · Eject All Disks · Toggle Hidden Files |

Restart, Shut Down, Log Out, Empty Trash and Quit All Applications ask first and do nothing when you
decline. Quit All Applications asks every app except Finder and 1search to quit normally, without
waiting for them, so an app with unsaved work can still ask you to save.

Turn Volume Up and Down round to the next multiple of 5 in their direction. Eject All Disks
ejects only local ejectable disks, never network volumes. Toggle Hidden Files flips Finder's
`AppleShowAllFiles` setting and restarts Finder.

Lock Screen and the media keys need Accessibility access, and the window and Finder actions need
Automation access; macOS asks the first time. A failing action shows its error
in the launcher's status line.

The extension lives in `app/extensions/system/init.lua` and ships with the app. Each action is one
row of its table: name, extra search words, the command to run, and whether to ask first.
