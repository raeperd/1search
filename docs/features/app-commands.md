# 1search commands

1search's own commands show up as launcher results, each subtitled `1search`. Type two or more
characters of a command's name: names that start with the text come first, then names with a word
that starts with it, then names whose words' initials start with it, then names that contain it
anywhere. Case is ignored. Enter runs the command.

| Command                | What it does                                                                     |
| ---------------------- | -------------------------------------------------------------------------------- |
| Open Config File       | Opens the config file in the default text editor, creating it as `{}`.         |
| Open Extensions Folder | Opens `~/.1search/extensions` in Finder.                                         |
| Open Data Folder       | Opens `~/.1search` in Finder.                                                    |
| Export Backup          | Zips `~/.1search` to `1search-backup-<yyyy-mm-dd-HHMM>.zip` and shows it.        |
| Import Backup          | Unzips the newest backup over `~/.1search`, after asking.                        |
| Check for Updates      | Opens the latest GitHub release, or the releases page when there is none.        |
| 1search Settings       | Opens the [settings window](config.md#settings-window), as Command-, does.       |
| About 1search          | Opens the repository page.                                                       |

## Backups

A backup is a zip of everything in the data folder (`~/.1search`) except `clipboard.json`, which
is clipboard history rather than setup. Export Backup writes it to `~/Desktop`; set `backup_dir` in
`config.json` to use another folder:

```json
{ "backup_dir": "/Users/me/Backups" }
```

Import Backup takes the newest `1search-backup-*.zip` in that folder, asks before restoring it,
and unzips it over the data folder: files in the backup replace the ones with the same name, and
files that are not in the backup stay.

The extension lives in `app/extensions/app/init.lua` and ships with the app.
