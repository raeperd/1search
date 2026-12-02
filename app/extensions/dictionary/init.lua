-- `define <word>` shows the word's entry from the Mac's dictionaries; Enter copies the definition.

return {
  keyword = "define",

  search = function(q, ctx)
    local word = q:match("^%s*(.-)%s*$")
    -- The app also runs keyword extensions on plain searches; a word is looked up only for `define`.
    if not ctx.keyword or word == "" then
      return {}
    end
    local definition = onesearch.dictionary.define(word)
    if not definition then
      return { { title = 'No definition for "' .. word .. '"', copy = word } }
    end
    return {
      { title = word, subtitle = definition:gsub("%s+", " "):match("^ ?(.-) ?$"), copy = definition },
      { title = "Open in Dictionary", url = "dict://" .. onesearch.url.encode(word) },
    }
  end,
}
