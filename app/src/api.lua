-- The part of the `onesearch` API that is written in Lua, over what extensions.rs gives natively.
-- It runs once in each extension's Lua state, before the extension loads.
-- `name` is the extension's; `link` hands a `onesearch://` link to the launcher.
local name, link = ...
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
