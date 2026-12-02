-- Quicklinks: saved destinations from <onesearch.dir>/quicklinks.json, read on every search.
-- A quicklink with {argument} also becomes a fallback row for whatever was typed.

local defaults = {
  { name = "Google", link = "https://www.google.com/search?q={argument}" },
  { name = "DuckDuckGo", link = "https://duckduckgo.com/?q={argument}" },
}

-- The argument names of `link` in the order they first appear, and the index of each name;
-- `{argument}` and `{query}` without a name are the argument named "".
local function arguments(link)
  local names, index = {}, {}
  for kind, attrs in link:gmatch("{(%a+)([^}]*)}") do
    local name = attrs:match('name="([^"]*)"') or ""
    if (kind == "argument" or kind == "query") and not index[name] then
      table.insert(names, name)
      index[name] = #names
    end
  end
  return names, index
end

-- `text` split into `count` values: a word each, the last one taking the rest.
local function split(text, count)
  local values = {}
  for i = 1, count - 1 do
    local word, rest = text:match("^(%S+)%s*(.*)$")
    if not word then
      return values
    end
    values[i], text = word, rest
  end
  values[count] = text ~= "" and text or nil
  return values
end

local date_codes = { yyyy = "%Y", MMMM = "%B", MM = "%m", dd = "%d", HH = "%H", mm = "%M", EEEE = "%A" }

-- Today in a pattern such as `yyyy-MM-dd`.
local function date(format)
  local out, i = {}, 1
  while i <= #format do
    local j = i
    while format:sub(j + 1, j + 1) == format:sub(i, i) do
      j = j + 1
    end
    local run = format:sub(i, j)
    table.insert(out, date_codes[run] or (run:gsub("%%", "%%%%")))
    i = j + 1
  end
  return os.date(table.concat(out))
end

-- The row that opens `quicklink` with the `typed` argument values filled in. Its title is `title`,
-- or the quicklink's name followed by the names of the arguments still to type.
local function row(quicklink, typed, score, title)
  local link = quicklink.link
  local names, index = arguments(link)
  local is_file = link:match("^[~/]") ~= nil
  local problem
  local target = link:gsub("{(%a+)([^}]*)}", function(kind, attrs)
    local text
    if kind == "argument" or kind == "query" then
      text = typed[index[attrs:match('name="([^"]*)"') or ""]] or attrs:match('default="([^"]*)"') or ""
    elseif kind == "clipboard" then
      text = onesearch.clipboard.read() or ""
      if text == "" then
        problem = "The clipboard is empty"
      end
    elseif kind == "date" then
      text = date(attrs:match('format="([^"]*)"') or "yyyy-MM-dd")
    else
      return nil
    end
    return (is_file or attrs:find("|%s*raw")) and text or onesearch.url.encode(text)
  end)
  if not title then
    title = quicklink.name
    for i, name in ipairs(names) do
      if name ~= "" and not typed[i] then
        title = title .. " " .. name .. "…"
      end
    end
  end
  if problem then
    return { title = title, subtitle = problem, score = score, run = function() end }
  elseif target:match("^[~/]") then
    target = target:gsub("^~", os.getenv("HOME"))
    return { title = title, subtitle = target, score = score, run = function() onesearch.open(target) end }
  end
  if not target:match("^%a[%w+.-]*:") and target:match("^[%w-]+%.[%w.-]*%a") then
    target = "https://" .. target
  end
  return { title = title, subtitle = target, url = target, score = score }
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
    local rows = {}
    for _, quicklink in ipairs(quicklinks) do
      local key, count = quicklink.name:lower(), #arguments(quicklink.link)
      local score = onesearch.match(q, quicklink.name)
      -- The defaults are only offered as fallbacks.
      if not text then
      elseif count > 0 and lower:sub(1, #key + 1) == key .. " " then
        table.insert(rows, row(quicklink, split(q:sub(#key + 2), count), 100))
      elseif score then
        table.insert(rows, row(quicklink, {}, score))
      end
      if count > 0 then
        -- Below every quicklink found by name.
        table.insert(rows, row(quicklink, { q }, 0, string.format('Search %s for "%s"', quicklink.name, q)))
      end
    end
    return rows
  end,
}
