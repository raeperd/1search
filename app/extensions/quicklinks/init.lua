-- Quicklinks: saved destinations from <onesearch.dir>/quicklinks.json, read on every search.
-- A quicklink with {argument} also becomes a fallback row for whatever was typed.

local path = onesearch.dir .. "/quicklinks.json"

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

-- Loads the file, lets `change` edit the list, and writes it back in the documented shape.
local function edit(change)
  local list = load() or {}
  change(list)
  onesearch.fs.write(path, onesearch.json.encode({ quicklinks = list }) .. "\n")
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

-- The row that opens `quicklink` with its placeholders filled in. `arguments` is the text typed
-- after its name, or a list of values. Its title is `title`, or the quicklink's name followed by
-- the names of the arguments still to type. A `saved` quicklink from the file gets the actions
-- that manage it.
local function row(quicklink, arguments, score, title, saved)
  local link = quicklink.link
  local is_file = link:match("^[~/]") ~= nil
  -- A value goes into a web link percent-encoded and into a file path as it is.
  local target, missing, problem = onesearch.placeholders.fill(link, { arguments = arguments, encode = not is_file })
  if not title then
    title = quicklink.name
    for _, name in ipairs(missing) do
      title = title .. " " .. name .. "…"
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
  if saved then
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
        return { { title = string.format('"%s" already exists', saved.name), subtitle = saved.link, run = function() end } }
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
      table.insert(rows, row(quicklink, {}, nil, nil, true))
    end
  end
  return rows
end

return {
  keyword = "ql",
  fallback = true,

  search = function(q, ctx)
    if ctx.keyword then
      return manage(q)
    elseif q == "" then
      return {}
    end
    local saved = load()

    local lower = q:lower()
    local rows = {}
    for _, quicklink in ipairs(saved or defaults) do
      local key, count = quicklink.name:lower(), #onesearch.placeholders.arguments(quicklink.link)
      local score = onesearch.match(q, quicklink.name)
      -- The defaults are only offered as fallbacks.
      if not saved then
      elseif count > 0 and lower:sub(1, #key + 1) == key .. " " then
        table.insert(rows, row(quicklink, q:sub(#key + 2), 100, nil, true))
      elseif score then
        table.insert(rows, row(quicklink, {}, score, nil, true))
      end
      if count > 0 then
        -- Below every quicklink found by name.
        table.insert(rows, row(quicklink, { q }, 0, string.format('Search %s for "%s"', quicklink.name, q)))
      end
    end
    return rows
  end,
}
