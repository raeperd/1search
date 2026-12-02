-- `emoji <text>` lists matching emoji and symbols; Enter copies the character.
local entries = {}
for _, list in ipairs({ require("data"), require("symbols") }) do
  for _, item in ipairs(list) do
    local words = {}
    for word in item[3]:gmatch("[%w&]+") do
      words[#words + 1] = word
    end
    entries[#entries + 1] = {
      char = item[1],
      name = item[2],
      keywords = item[3],
      words = words,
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
    -- The best 30; text inside a keyword ranks below every other match, and equal scores keep the list's order.
    local results = {}
    for i, entry in ipairs(entries) do
      local score = onesearch.match(q, entry.name, entry.words) or entry.keywords:find(q, 1, true) and 30
      if score then
        results[#results + 1] =
          { title = entry.char .. " " .. entry.name, subtitle = entry.keywords, copy = entry.char, score = score, order = i }
      end
    end
    table.sort(results, function(a, b) return a.score > b.score or a.score == b.score and a.order < b.order end)
    return { table.unpack(results, 1, math.min(#results, 30)) }
  end,
}
