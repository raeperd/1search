-- `emoji <text>` lists matching emoji and symbols; Enter copies the character.
local entries = {}
for _, list in ipairs({ require("data"), require("symbols") }) do
  for _, item in ipairs(list) do
    local text = item[2] .. " " .. item[3]
    entries[#entries + 1] = {
      char = item[1],
      name = item[2],
      keywords = item[3],
      text = text,
      words = " " .. text:gsub("[^%w&]+", " "),
    }
  end
end

-- The app also runs keyword extensions on plain searches, so remember whether the keyword was typed.
local keyword = "emoji"
local keyed = false

return {
  keyword = keyword,

  query = function(q)
    keyed = q:sub(1, #keyword + 1) == keyword .. " "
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
        results[#results + 1] = { title = entry.char .. " " .. entry.name, subtitle = entry.keywords, copy = entry.char }
      end
    end
    return results
  end,
}
