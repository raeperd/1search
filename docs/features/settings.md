# System Settings panes

Type part of a System Settings pane's name, such as `blue` or `displ`, and the pane shows up as a row subtitled **System Settings**. Enter opens that pane directly.

The extension ships in `app/extensions/settings/init.lua`. It keeps one table of panes: the name, the `x-apple.systempreferences:` URL that opens it, and a few extra search words, so `monitor` finds Displays, `wifi` finds Wi-Fi and `dock` finds Desktop & Dock. Names follow the macOS 26 sidebar; older names are extra words, so `control center` finds Menu Bar and `handoff` finds AirDrop & Continuity.

## Matching

- Text shorter than 2 characters lists no pane. No keyword is needed.
- A pane matches when the text, ignoring case, starts its name, starts a word in its name, starts one of its extra words, starts the initials of its name's words, or is anywhere in its name.
- Name matches come first, then word matches, extra-word matches, initials and text anywhere in the name. At most 5 rows.

## Panes

The table covers the sidebar panes and the most used sub-panes, including the Privacy & Security lists, titled `Privacy & Security › <list>`, for Accessibility, Full Disk Access, Automation, Camera, Microphone and Screen & System Audio Recording. Each URL was opened on macOS 26 to check it lands on the right pane.

Two panes are left out. Mouse only appears with a mouse attached, so its URL could not be checked. Screen Saver is now part of Wallpaper, so `screen saver` finds Wallpaper.
