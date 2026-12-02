-- Quicklinks: saved destinations from <onesearch.dir>/quicklinks.json, read on every search.
-- A quicklink with {argument} also becomes a fallback row for whatever was typed.

local defaults = {
  { name = "Google", link = "https://www.google.com/search?q={argument}" },
  { name = "DuckDuckGo", link = "https://duckduckgo.com/?q={argument}" },
}

local function has_argument(link)
  return link:find("{argument}", 1, true) or link:find("{query}", 1, true)
end

-- The row that opens `link` with `argument` filled in.
local function row(title, link, argument)
  local is_file = link:match("^[~/]") ~= nil
  local function value(text)
    return is_file and text or onesearch.url.encode(text)
  end
  local target = link:gsub("{(%a+)}", function(name)
    if name == "argument" or name == "query" then
      return value(argument)
    elseif name == "clipboard" then
      return value(onesearch.clipboard.read() or "")
    elseif name == "date" then
      return value(os.date("%Y-%m-%d"))
    end
  end)
  if is_file then
    target = target:gsub("^~", os.getenv("HOME"))
    return { title = title, subtitle = target, run = function() onesearch.open(target) end }
  end
  if not target:match("^%a[%w+.-]*:") and target:match("^[%w-]+%.[%w.-]*%a") then
    target = "https://" .. target
  end
  return { title = title, subtitle = target, url = target }
end

return {
  fallback = true,
  search = function(q)
    q = q:match("^%s*(.-)%s*$")
    if q == "" then
      return {}
    end
    local text = onesearch.fs.read(onesearch.dir .. "/quicklinks.json")
    local quicklinks = defaults
    if text then
      local data = onesearch.json.decode(text)
      quicklinks = data.quicklinks or data
    end

    local lower = q:lower()
    local by_name, by_word, fallbacks = {}, {}, {}
    for _, quicklink in ipairs(quicklinks) do
      local name, link = quicklink.name, quicklink.link
      local key, takes_argument = name:lower(), has_argument(link)
      -- The defaults are only offered as fallbacks.
      if not text then
      elseif takes_argument and lower:sub(1, #key + 1) == key .. " " then
        table.insert(by_name, row(name, link, q:sub(#key + 2)))
      elseif key:sub(1, #lower) == lower then
        table.insert(by_name, row(name, link, ""))
      elseif (" " .. key):find(" " .. lower, 1, true) then
        table.insert(by_word, row(name, link, ""))
      end
      if takes_argument then
        table.insert(fallbacks, row(string.format('Search %s for "%s"', name, q), link, q))
      end
    end

    local rows = {}
    for _, list in ipairs({ by_name, by_word, fallbacks }) do
      for _, r in ipairs(list) do
        table.insert(rows, r)
      end
    end
    return rows
  end,
}
