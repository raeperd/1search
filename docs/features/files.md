# File search

Type `file` and part of a name, such as `file invoice`, and 1search lists up to 20 files and folders
in your home folder whose name contains the text. Spotlight finds them (`mdfind -name`), so there is
no index of its own and nothing to set up; a file appears once Spotlight has indexed it.

Without the keyword, any search of three or more characters also lists up to 5 matching files, below
the apps.

Each row shows the file name, with its folder as the subtitle (your home folder is written `~`).
Press Enter to open it as Finder would.

Names that start with the text come first, then shorter paths. Anything under `~/Library` or inside
an application bundle is left out. Matching ignores case.

The extension lives in `app/extensions/files/init.lua` and ships with the app.
