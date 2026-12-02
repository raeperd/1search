# Custom commands

Keep named shell commands in `~/.1search/commands.json` and run them by typing their name. The file
is read on every search, so an edit applies at once.

```json
{ "commands": [
  { "name": "Sleep displays", "command": "/usr/bin/pmset displaysleepnow", "confirm": false },
  { "name": "Deploy", "command": "./deploy.sh \"$1\"", "dir": "~/code/site" }
] }
```

| Field | Meaning |
| --- | --- |
| `name` | What you search for. Only the name is searched, never the command text. |
| `command` | The shell command. |
| `dir` | The folder it runs in; `~` is your home folder. Without it, your home folder. |
| `confirm` | Ask before running. On unless set to `false`. |

A command is listed when its name starts with what you typed, then when one of its words does. The
row shows the name, with the command below it.

Enter runs `/bin/zsh -lc <command>`. Words typed after the full name become the arguments `$1`,
`$2` …: `deploy staging` runs Deploy with `$1` set to `staging`. They are never inserted into the
command text, so `; rm -rf ~` is only a string the script can read.

With `confirm` on, a dialog shows the command's name and full text first; nothing runs if you
cancel.

When the command succeeds, what it printed (trimmed) goes on the clipboard, if anything. When it
exits non-zero, the status line shows the last line of its error output. A command gets 30 seconds,
counted from Enter so the confirmation dialog uses part of it, and is stopped after that.

## Run Shell Command

Type `>` followed by a command, such as `> ls ~/Downloads`, to get a single row `Run "ls
~/Downloads"`. Enter runs it the same way as a custom command, from your home folder and without
confirmation, and copies its output. `>` and a space work as a keyword, so no other source lists
anything for that text.

The extension lives in `app/extensions/commands/init.lua` and ships with the app.
