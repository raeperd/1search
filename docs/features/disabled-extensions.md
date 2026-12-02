# Turning extensions off

The config file's `disabled` list names extensions that are not loaded, bundled or user ones. An
extension that is off does nothing: it is not loaded, never runs a search and holds no thread.

```json
{
  "disabled": ["calculator", "stock.lua"]
}
```

Each name is the extension's folder or file name, as the status line shows it after `Loaded`: a
folder such as `calculator`, or a file such as `stock.lua`. A user extension that replaces a bundled
one has the same name, so the name turns off both.

Saving the config applies the list at once. An extension added to the list is unloaded and the
status line shows `Disabled <name>`; one taken off the list loads again and shows `Loaded <name>`.

The control command `snapshot` lists the loaded extensions as `extensions`, each with its `name`
and whether it is `bundled`, so a settings screen can show what is on.

Tests: `app/tests/disabled.rs`.
