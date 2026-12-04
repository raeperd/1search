-- The part of the `onesearch` API that is written in Lua, over what extensions.rs gives natively,
-- and the loading of the extension. It runs once in each extension's Lua state.
-- `name` is the extension's and `entry` its file; `link` hands a `onesearch://` link to the
-- launcher; `current` is the seq of the latest search.
local name, entry, link, current = ...
local api = onesearch
local home = os.getenv("HOME")

local function expand(path)
  if path == "~" then
    return home
  end
  return path:sub(1, 2) == "~/" and home .. path:sub(2) or path
end

local function expanding(native)
  return function(path, ...)
    return native(expand(path), ...)
  end
end
api.fs.list, api.fs.stat, api.plist.read = expanding(api.fs.list), expanding(api.fs.stat), expanding(api.plist.read)

-- A file that cannot be read or parsed is an error, so `set` never writes over it.
local store = api.dir .. "/data/" .. name:gsub("%.lua$", "") .. ".json"
local function stored()
  local file, message, code = io.open(store)
  if not file then
    -- 2 is ENOENT: no file yet is an empty store.
    if code == 2 then
      return {}
    end
    error(message, 0)
  end
  local text = assert(file:read("a"))
  file:close()
  return api.json.decode(text)
end
api.store = {
  get = function(key)
    return stored()[key]
  end,
  set = function(key, value)
    local values = stored()
    values[key] = value
    local file = io.open(store, "w")
    if not file then
      api.exec("/bin/mkdir", { "-p", api.dir .. "/data" })
      file = assert(io.open(store, "w"))
    end
    assert(file:write(api.json.encode(values)))
    file:close()
  end,
}

api.url = {
  encode = function(text)
    return (text:gsub("[^%w%-_.~]", function(byte)
      return ("%%%02X"):format(byte:byte())
    end))
  end,
}

function api.confirm(message)
  -- Tests answer through the environment instead of a dialog.
  if os.getenv("NATIVECAST_CONTROL") then
    return os.getenv("NATIVECAST_CONFIRM") == "yes"
  end
  local script = { "-e", "on run argv", "-e", "display dialog (item 1 of argv)", "-e", "end run", message }
  return select(2, api.exec("/usr/bin/osascript", script)) == 0
end

-- Opens a path or a URL as a double click in Finder would. A test names another program in
-- NATIVECAST_OPEN, which runs in place of `open` and writes its arguments down.
function api.open(target)
  if target:find("^onesearch://") then
    return link(target)
  end
  if select(2, api.exec(os.getenv("NATIVECAST_OPEN") or "/usr/bin/open", { target })) ~= 0 then
    error("could not open " .. target, 0)
  end
end

-- The `n` rows the list would put first, for an extension that lists only its best few. `rows` are
-- any tables with a `score`, so matches can be ranked before their rows are built. Equal scores
-- keep the order they came in, as they do in the list.
function api.best(rows, n)
  local ranked = {}
  for at, row in ipairs(rows) do
    ranked[at] = { row = row, at = at, score = row.score or 50 }
  end
  table.sort(ranked, function(a, b)
    if a.score ~= b.score then
      return a.score > b.score
    end
    return a.at < b.at
  end)
  local best = {}
  for at = 1, math.min(n, #ranked) do
    best[at] = ranked[at].row
  end
  return best
end

local dir = entry:match("^(.*)/")
package.path = dir .. "/?.lua;" .. dir .. "/?/init.lua;" .. package.path
local module = dofile(entry)
if type(module) ~= "table" or not (module.search or module.query) then
  error("the returned table has neither `search` nor `query`", 0)
end

-- A folder extension's `icon.svg` is the icon of its rows that name none.
local default_icon = entry:match("/init%.lua$") and api.fs.stat(dir .. "/icon.svg") and dir .. "/icon.svg" or nil

-- What Enter and the row actions do, for the rows of the latest search this extension answered.
local callbacks = {}

-- The first of `run`, `url` and `copy` the table has; with none, copying the title.
local function action(item, title)
  local url, text = item.url, item.copy or title
  callbacks[#callbacks + 1] = item.run
    or url and function() api.open(url) end
    or function() api.clipboard.write(text) end
  return #callbacks
end

-- The rows the extension lists for `query`, as the launcher takes them: a row that names no
-- score gets 50. `keyword` says the extension's keyword was typed, so `query` is the text after it.
local function search(seq, query, keyword)
  local found = module.search(query, {
    keyword = keyword,
    cancelled = function()
      return current() ~= seq
    end,
  })
  callbacks = { seq = seq }
  local rows = {}
  for at, item in ipairs(type(found) == "table" and found or {}) do
    local title, actions = item.title .. "", {}
    for n, extra in ipairs(item.actions or {}) do
      actions[n] = { title = extra.title .. "", action = action(extra, extra.title) }
    end
    local icon = item.icon or default_icon
    rows[at] = {
      title = title,
      subtitle = (item.subtitle or "") .. "",
      icon = icon and (icon:sub(1, 1) == "/" and icon or dir .. "/" .. icon),
      score = item.score or 50,
      action = action(item, title),
      actions = actions,
    }
  end
  return rows
end

-- Calls the callback at `index` of search `seq`; false when a newer search has replaced its rows.
local function run(seq, index)
  local callback = callbacks.seq == seq and callbacks[index]
  if callback then
    callback()
  end
  return callback ~= nil and callback ~= false
end

local declared = {
  keyword = module.keyword,
  query = module.query ~= nil,
  empty = module.empty == true,
  copied = module.copied ~= nil,
}
return declared, module.search and search or nil, module.query, run, module.copied
