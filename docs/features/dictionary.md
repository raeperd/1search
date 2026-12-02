# Define Word

Type `define` and a word to look it up in the dictionaries on your Mac. The first row shows the
word as its title and the definition, flattened to one line, as its subtitle. Enter copies the
whole definition. The second row, **Open in Dictionary**, opens the word in Dictionary.app through
a `dict://` link.

When no dictionary knows the word, the only row says `No definition for "<word>"`, and Enter
copies the word. Without the keyword the extension shows nothing.

The extension ships in `app/extensions/dictionary` and asks `onesearch.dictionary.define(word)`
for the text. Lookups stay on your Mac.
