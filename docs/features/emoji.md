# Emoji and symbols

Type `emoji` and a word to search emoji and common symbols. Enter pastes the character into
the app you were working in, as [`onesearch.paste`](native-api.md#paste) does, so it also stays
on the clipboard. The `Copy to Clipboard` action copies it without pasting.

- `emoji grin` lists 😀 grinning face, 😁 beaming face with smiling eyes, and the rest.
- Rows whose name starts with the text come first, then rows where a word starts with it,
  then rows whose words' initials start with it (`gf` for grinning face), then rows that
  contain it anywhere. At most 30 rows show.
- The text matches the name and the Unicode group and subgroup, so `emoji transport-air`
  and `emoji animal` work too.
- Without the `emoji` keyword the extension lists nothing, so ordinary searches stay clean.

## Pinned and frequently used

`emoji` with no text lists the pinned emoji, in the order you pinned them, then up to 30 of the
emoji you chose most often with Enter, most used first. Every row has a `Pin` or `Unpin`
action. Pins and counts live in `<onesearch.dir>/data/emoji.json`.

## Skin tone

Set `skin_tone` in `config.json` to `"light"`, `"medium-light"`, `"medium"`, `"medium-dark"` or
`"dark"`, and emoji that take a skin tone, such as 👋 or 🧑‍🤝‍🧑, show and paste in that tone:

```json
{ "skin_tone": "medium" }
```

Without it they show in the default yellow. The setting is read on every search, so a change
shows on the next one. Pins and counts belong to the emoji, whatever its tone.

A grid view is not part of this extension.

The extension lives in `app/extensions/emoji/`:

- `data.lua` holds every fully-qualified emoji from the latest Unicode `emoji-test.txt`,
  without skin-tone variants, names lower-cased. An emoji that takes a skin tone also records
  its light-skin-tone form; the extension swaps 🏻 in it for the configured tone. It is
  generated; do not edit it.
- `symbols.lua` holds a hand-written list of common symbols: arrows, the Mac modifier keys
  ⌘ ⌥ ⌃ ⇧, ✓ ✗, © ® ™, °, …, —, math signs and currency signs.

Both load once when the extension loads.

## Regenerating the data

```sh
python3 scripts/generate-emoji.py            # downloads the latest version
python3 scripts/generate-emoji.py path/to/emoji-test.txt
```

The current file comes from Emoji 18.0,
<https://unicode.org/Public/emoji/latest/emoji-test.txt>.

## Licence

`data.lua` is derived from Unicode data files, © Unicode, Inc., used under the
Unicode License v3 (<https://www.unicode.org/license.txt>); see the terms of use at
<https://www.unicode.org/terms_of_use.html>.
