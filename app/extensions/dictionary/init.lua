-- `define <word>` shows the word's entry from the Mac's dictionaries; Enter copies the definition.

-- The app also runs keyword extensions on plain searches, so remember whether the keyword was typed.
local keyword = "define"
local keyed = false

return {
  keyword = keyword,

  query = function(q)
    keyed = q:sub(1, #keyword + 1) == keyword .. " "
  end,

  search = function(q)
    local word = q:match("^%s*(.-)%s*$")
    if not keyed or word == "" then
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
