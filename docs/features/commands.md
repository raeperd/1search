# Custom commands

Keep named shell commands in `~/.1search/commands.json` and run them by typing their name. The file
is read on every search, so an edit applies at once.

```json
{ "commands": [
  { "name": "Sleep displays", "command": "/usr/bin/pmset displaysleepnow", "confirm": false },
  { "name": "Deploy", "command": "./deploy.sh \"$1\" \"$2\"", "dir": "~/code/site",
    "arguments": ["Environment", "Tag?"], "output": true, "env": true }
] }
```

| Field | Meaning |
| --- | --- |
| `name` | What you search for. Only the name is searched, never the command text. |
| `command` | The shell command. |
| `dir` | The folder it runs in; `~` is your home folder. Without it, your home folder. |
| `confirm` | Ask before running. On unless set to `false`. |
| `arguments` | Names for `$1`, `$2` …; a name ending in `?` is optional. |
| `output` | Write what the command prints to a file and open it, instead of copying it. |
| `env` | Load your `.zshrc` by running `/bin/zsh -ilc`, so aliases and `PATH` changes work. Slower to start. |

A command is listed when its name starts with what you typed, then when one of its words does, then
when the initials of its words do, then when the text is anywhere in its name. The row shows the
name, with the command below it.

Enter runs `/bin/zsh -lc <command>`, or `-ilc` with `env` on. Words typed after the full name become
the arguments `$1`, `$2` …: `deploy staging` runs Deploy with `$1` set to `staging`. They are never
inserted into the command text, so `; rm -rf ~` is only a string the script can read. Every command
runs with `ONESEARCH=1` set, so a `.zshrc` can skip slow setup with `[[ -n $ONESEARCH ]] && return`.

The names of arguments not typed yet follow the name in the row, as in `Deploy Environment… Tag…`.
Enter with a required one missing runs nothing and puts `Deploy ` back in the search field to type
it.

With `confirm` on, a dialog shows the command's name and full text first; nothing runs if you
cancel.

With `output` on, the command line, its exit status and how long it took (in whole seconds), then
its standard output and standard error, go to `~/.1search/output/<name>.txt`, which opens when the
command finishes. Nothing is copied and a failure shows no error, since the file has it.

Otherwise, when the command succeeds, what it printed (trimmed) goes on the clipboard, if anything.
When it exits non-zero, the status line shows the last line of its error output. A command gets 30
seconds, counted from Enter so the confirmation dialog uses part of it, and is stopped after that.

## Import Raycast Scripts

Already have a folder of [Raycast script commands](https://github.com/raycast/script-commands)?
Point `raycast_scripts_dir` in `~/.1search/config.json` at it and run **Import Raycast Scripts**.

A file in that folder is imported when it starts with `#!` and carries an `@raycast.title`
comment. Its custom command calls the script file directly with the typed arguments, so the script
must be executable. The comments fill in the fields:

- `@raycast.title` gives `name`.
- `@raycast.mode` set to `compact` or `fullOutput` turns on `output`.
- `@raycast.needsConfirmation true` turns on `confirm`; otherwise it is off.
- The `placeholder` of `@raycast.argument1`, `2` and `3` names each entry of `arguments`, with `?`
  added when the argument is `optional`.
- `@raycast.currentDirectoryPath` gives `dir`, which is the scripts folder when it is missing.

Before writing, a dialog asks to add the number of new commands. A script whose name is already in
`commands.json` is left out, so a second import of the same folder adds nothing. The import writes
`commands.json` back in its own layout.

## Run Shell Command

Type `>` followed by a command, such as `> ls ~/Downloads`, to get a single row `Run "ls
~/Downloads"`. Enter runs it the same way as a custom command, from your home folder and without
confirmation, with its output in `~/.1search/output/Run Shell Command.txt`. `>` and a space work as
a keyword, so no other source lists anything for that text.

The extension lives in `app/extensions/commands/init.lua` and ships with the app.
