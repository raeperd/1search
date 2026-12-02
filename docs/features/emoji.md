# Emoji and symbols

Type `emoji` and a word to search emoji and common symbols. Enter copies the character.

- `emoji grin` lists 😀 grinning face, 😁 beaming face with smiling eyes, and the rest.
- Rows whose name starts with the text come first, then rows where a word starts with it,
  then rows that contain it anywhere. At most 30 rows show.
- The text matches the name and the Unicode group and subgroup, so `emoji transport-air`
  and `emoji animal` work too.
- Without the `emoji` keyword the extension lists nothing, so ordinary searches stay clean.

This is a searchable list. Skin tones, pins and a grid are not part of it.

The extension lives in `app/extensions/emoji/`:

- `data.lua` holds every fully-qualified emoji from the latest Unicode `emoji-test.txt`,
  without skin-tone variants, names lower-cased. It is generated; do not edit it.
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
