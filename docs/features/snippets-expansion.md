# Snippet keyword expansion

Give a [snippet](snippets.md) a keyword. Typing that keyword in any app then replaces it with
the snippet's body. The keyword goes in the front matter:

```markdown
---
name: Signature
keyword: ;sig
---
Best regards,
Rae
```

Expansion is off by default. Turn it on in `~/.1search/config.json`:

```json
{ "snippet_expansion": true }
```

## How it matches

- Keywords are not case-sensitive. When two keywords match, the longer one wins.
- 1search keeps the last 256 characters you typed. Backspace removes the last one.
- That memory is cleared in these cases:
  - you switch apps;
  - you press an arrow key;
  - you press a shortcut with Cmd, Ctrl or Option;
  - you stop typing for 15 seconds.
- Nothing is read or expanded while macOS Secure Event Input is on, as in password fields.
- Snippet files are read again on every key press, so a new keyword works at once.

## How the text gets in

1search presses Backspace once for each character of the keyword. It then pastes the body the
way `onesearch.paste` does: it puts the body on the clipboard and presses Cmd+V. The body goes in
as written, including its last line break. Placeholders such as `{date}` are not filled in.

## Permissions

Expansion needs two permissions under System Settings > Privacy & Security. Input Monitoring
lets 1search watch the keyboard, and Accessibility lets it press keys. To watch the keyboard,
1search uses a listen-only event tap, set up when the app starts. If 1search gets the permission
later, quit and reopen it. The tap keeps running while
the setting is off, so turning the setting on works at once, but it ignores every key until then.
