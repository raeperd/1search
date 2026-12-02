-- `emoji <text>` lists matching emoji and symbols; Enter pastes the character into the app in front.
-- `emoji` alone lists the pinned emoji, then the most used ones.
local entries, by_char = {}, {}
for _, list in ipairs({ require("data"), require("symbols") }) do
  for _, item in ipairs(list) do
    local words = {}
    for word in item[3]:gmatch("[%w&]+") do
      words[#words + 1] = word
    end
    local entry = {
      char = item[1],
      name = item[2],
      keywords = item[3],
      light = item[4],
      words = words,
    }
    entries[#entries + 1] = entry
    by_char[entry.char] = entry
  end
end

local tones = { light = "🏻", ["medium-light"] = "🏼", medium = "🏽", ["medium-dark"] = "🏾", dark = "🏿" }

-- The app also runs keyword extensions on plain searches, so remember whether the keyword was typed.
local keyword = "emoji"
local keyed = false

-- Pins and use counts are kept by the emoji without a skin tone, so changing the tone keeps them.
local function row(entry, tone, pins)
  local char = tone and entry.light and entry.light:gsub("🏻", tone) or entry.char
  local pinned = false
  for _, pin in ipairs(pins) do
    pinned = pinned or pin == entry.char
  end
  return {
    title = char .. " " .. entry.name,
    subtitle = entry.keywords,
    run = function()
      local counts = onesearch.store.get("counts") or {}
      counts[entry.char] = (counts[entry.char] or 0) + 1
      onesearch.store.set("counts", counts)
      onesearch.paste(char)
    end,
    actions = {
      { title = "Copy to Clipboard", copy = char },
      pinned and {
        title = "Unpin",
        run = function()
          local kept = {}
          for _, pin in ipairs(onesearch.store.get("pins") or {}) do
            if pin ~= entry.char then
              kept[#kept + 1] = pin
            end
          end
          onesearch.store.set("pins", kept)
        end,
      } or {
        title = "Pin",
        run = function()
          local saved = onesearch.store.get("pins") or {}
          saved[#saved + 1] = entry.char
          onesearch.store.set("pins", saved)
        end,
      },
    },
  }
end

local function favourites(tone, pins)
  local results, shown = {}, {}
  for _, char in ipairs(pins) do
    if by_char[char] then
      results[#results + 1] = row(by_char[char], tone, pins)
      shown[char] = true
    end
  end
  local used = {}
  for char, count in pairs(onesearch.store.get("counts") or {}) do
    if by_char[char] and not shown[char] then
      used[#used + 1] = { char = char, count = count }
    end
  end
  table.sort(used, function(a, b)
    return a.count > b.count or a.count == b.count and a.char < b.char
  end)
  for i = 1, math.min(#used, 30) do
    results[#results + 1] = row(by_char[used[i].char], tone, pins)
  end
  return results
end

return {
  keyword = keyword,

  query = function(q)
    keyed = q == keyword or q:sub(1, #keyword + 1) == keyword .. " "
  end,

  search = function(q)
    if not keyed then
      return {}
    end
    local ok, config = pcall(onesearch.json.decode, onesearch.fs.read(onesearch.dir .. "/config.json") or "{}")
    local tone = ok and type(config) == "table" and tones[config.skin_tone]
    local pins = onesearch.store.get("pins") or {}
    q = q:lower()
    if q == "" then
      return favourites(tone, pins)
    end
    -- The best 30; text inside a keyword ranks below every other match, and equal scores keep the list's order.
    local matches = {}
    for i, entry in ipairs(entries) do
      local score = onesearch.match(q, entry.name, entry.words) or entry.keywords:find(q, 1, true) and 30
      if score then
        matches[#matches + 1] = { entry = entry, score = score, order = i }
      end
    end
    table.sort(matches, function(a, b) return a.score > b.score or a.score == b.score and a.order < b.order end)
    local results = {}
    for i = 1, math.min(#matches, 30) do
      results[i] = row(matches[i].entry, tone, pins)
      results[i].score = matches[i].score
    end
    return results
  end,
}
