-- Quicklinks: saved destinations from <onesearch.dir>/quicklinks.json, read on every search.
-- A quicklink with {argument} also becomes a fallback row for whatever was typed.

local path = onesearch.dir .. "/quicklinks.json"

-- The app also runs keyword extensions on plain searches, so remember whether the keyword was typed.
local keyword = "ql"
local keyed = false

local defaults = {
  { name = "Google", link = "https://www.google.com/search?q={argument}" },
  { name = "DuckDuckGo", link = "https://duckduckgo.com/?q={argument}" },
}

-- The saved quicklinks, or nil without a quicklinks.json.
local function load()
  local text = onesearch.fs.read(path)
  if text then
    local data = onesearch.json.decode(text)
    return data.quicklinks or data
  end
end

local function encode(value)
  if type(value) == "string" then
    return '"' .. value:gsub('[%c"\\]', function(c) return string.format("\\u%04x", c:byte()) end) .. '"'
  elseif type(value) == "table" then
    local keys, fields = {}, {}
    for key in pairs(value) do
      table.insert(keys, key)
    end
    table.sort(keys)
    for _, key in ipairs(keys) do
      table.insert(fields, encode(key) .. ": " .. encode(value[key]))
    end
    return "{ " .. table.concat(fields, ", ") .. " }"
  end
  return tostring(value)
end

-- Loads the file, lets `change` edit the list, and writes it back in the documented shape.
local function edit(change)
  local list = load() or {}
  change(list)
  local items = {}
  for _, quicklink in ipairs(list) do
    table.insert(items, "    " .. encode(quicklink))
  end
  onesearch.fs.write(path, '{\n  "quicklinks": [\n' .. table.concat(items, ",\n") .. "\n  ]\n}\n")
end

-- Edits the saved quicklink with this name and link: `change(list, index)`.
local function edit_saved(quicklink, change)
  edit(function(list)
    for i, saved in ipairs(list) do
      if saved.name == quicklink.name and saved.link == quicklink.link then
        return change(list, i)
      end
    end
  end)
end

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
  if is_file then
    target = target:gsub("^~", os.getenv("HOME"))
  elseif not target:match("^%a[%w+.-]*:") and target:match("^[%w-]+%.[%w.-]*%a") then
    target = "https://" .. target
  end
  local default = is_file and { run = function() onesearch.open(target) end } or { url = target }
  local result = { title = title, subtitle = target, score = score, run = default.run, url = default.url }
  if problem then
    result.subtitle, result.run, result.url = problem, function() end, nil
  elseif quicklink.app then
    result.run, result.url = function() onesearch.exec("/usr/bin/open", { "-a", quicklink.app, target }) end, nil
  end
  if quicklink.saved then
    result.actions = {
      { title = "Copy Link", copy = quicklink.link },
      {
        title = quicklink.pinned and "Unpin" or "Pin",
        run = function() edit_saved(quicklink, function(list, i) list[i].pinned = not quicklink.pinned or nil end) end,
      },
      {
        title = "Duplicate",
        run = function()
          edit_saved(quicklink, function(list, i)
            table.insert(list, i + 1, { name = quicklink.name .. " copy", link = quicklink.link, app = quicklink.app })
          end)
        end,
      },
      {
        title = "Delete",
        run = function()
          if onesearch.confirm(string.format('Delete the quicklink "%s"?', quicklink.name)) then
            edit_saved(quicklink, table.remove)
          end
        end,
      },
    }
    if quicklink.app and not problem then
      table.insert(result.actions, { title = "Open With Default App", run = default.run, url = default.url })
    end
  end
  return result
end

-- `ql` lists every quicklink, pinned first, then by name; `ql <text>` filters them by name, and
-- `ql add <name> <link>` saves a new one.
local function manage(q)
  local list = load() or {}
  local name, link = q:match("^add%s+(.-)%s+(%S+)$")
  if name then
    for _, saved in ipairs(list) do
      if saved.name:lower() == name:lower() or saved.link == link then
        return { { title = string.format('"%s" already exists', saved.name), subtitle = saved.link } }
      end
    end
    return { {
      title = string.format('Create quicklink "%s"', name),
      subtitle = link,
      run = function() edit(function(saved) table.insert(saved, { name = name, link = link }) end) end,
    } }
  end
  table.sort(list, function(a, b)
    if (a.pinned or false) ~= (b.pinned or false) then
      return a.pinned or false
    end
    return a.name:lower() < b.name:lower()
  end)
  local rows = {}
  for _, quicklink in ipairs(list) do
    if q == "" or onesearch.match(q, quicklink.name) then
      quicklink.saved = true
      table.insert(rows, row(quicklink, {}))
    end
  end
  return rows
end

return {
  keyword = keyword,
  fallback = true,

  query = function(q)
    keyed = q == keyword or q:sub(1, #keyword + 1) == keyword .. " "
  end,

  search = function(q)
    q = q:match("^%s*(.-)%s*$")
    if keyed then
      return manage(q)
    elseif q == "" then
      return {}
    end
    local saved = load()

    local lower = q:lower()
    local rows = {}
    for _, quicklink in ipairs(saved or defaults) do
      local key, count = quicklink.name:lower(), #arguments(quicklink.link)
      local score = onesearch.match(q, quicklink.name)
      quicklink.saved = saved ~= nil
      -- The defaults are only offered as fallbacks.
      if not saved then
      elseif count > 0 and lower:sub(1, #key + 1) == key .. " " then
        table.insert(rows, row(quicklink, split(q:sub(#key + 2), count), 100))
      elseif score then
        table.insert(rows, row(quicklink, {}, score))
      end
      if count > 0 then
        -- Below every quicklink found by name.
        local fallback = row(quicklink, { q }, 0, string.format('Search %s for "%s"', quicklink.name, q))
        fallback.actions = nil
        table.insert(rows, fallback)
      end
    end
    return rows
  end,
}
