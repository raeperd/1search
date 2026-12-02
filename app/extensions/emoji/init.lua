-- `emoji <text>` lists matching emoji and symbols; Enter copies the character.
local entries = {}
for _, list in ipairs({ require("data"), require("symbols") }) do
  for _, item in ipairs(list) do
    local char, name, keywords = item[1], item[2], item[3]
    entries[#entries + 1] = {
      char = char,
      name = name,
      text = name .. " " .. keywords,
      words = " " .. (name .. " " .. keywords):gsub("[^%w&]+", " "),
      subtitle = keywords,
    }
  end
end

-- The app also runs keyword extensions on plain searches, so remember whether the keyword was typed.
local keyed = false

return {
  keyword = "emoji",

  query = function(q)
    keyed = q:match("^emoji ") ~= nil
  end,

  search = function(q)
    q = q:lower()
    if not keyed or q == "" then
      return {}
    end
    local ranked = { {}, {}, {} }
    for _, entry in ipairs(entries) do
      local rank = entry.name:sub(1, #q) == q and 1
        or entry.words:find(" " .. q, 1, true) and 2
        or entry.text:find(q, 1, true) and 3
      if rank then
        table.insert(ranked[rank], entry)
      end
    end
    local results = {}
    for _, bucket in ipairs(ranked) do
      for _, entry in ipairs(bucket) do
        if #results == 30 then
          return results
        end
        results[#results + 1] = { title = entry.char .. " " .. entry.name, subtitle = entry.subtitle, copy = entry.char }
      end
    end
    return results
  end,
}
