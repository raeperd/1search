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

function api.fs.read(path)
  local file, message, code = io.open(expand(path), "rb")
  if not file then
    -- 2 is ENOENT: a missing file reads as nil, and any other failure is an error.
    if code == 2 then
      return nil
    end
    error(message, 0)
  end
  local text = assert(file:read("a"))
  file:close()
  return text
end

for write, mode in pairs({ write = "wb", append = "ab" }) do
  api.fs[write] = function(path, text)
    path = expand(path)
    local file = io.open(path, mode)
    if not file then
      api.exec("/bin/mkdir", { "-p", path:match("^(.*)/") })
      file = assert(io.open(path, mode))
    end
    assert(file:write(text))
    file:close()
  end
end

local list = api.fs.list
function api.fs.list(dir, order)
  return list(expand(dir), order)
end

-- A file that cannot be read or parsed is an error, so `set` never writes over it.
local store = api.dir .. "/data/" .. name:gsub("%.lua$", "") .. ".json"
local function stored()
  local text = api.fs.read(store)
  return text and api.json.decode(text) or {}
end
api.store = {
  get = function(key)
    return stored()[key]
  end,
  set = function(key, value)
    local values = stored()
    values[key] = value
    api.fs.write(store, api.json.encode(values))
  end,
}

api.url = {
  encode = function(text)
    return (text:gsub("[^%w%-_.~]", function(byte)
      return ("%%%02X"):format(byte:byte())
    end))
  end,
}

api.http = {
  -- The body and the status. `exec` ends a request that outlasts the call it is made in.
  get = function(url)
    local out, status, err = api.exec("/usr/bin/curl", { "-q", "-sSL", "--compressed", "-w", "\n%{http_code}", url })
    if status ~= 0 then
      error(err, 0)
    end
    local body, code = out:match("^(.*)\n(%d+)$")
    return body, tonumber(code)
  end,
}

function api.clipboard.read()
  return (api.exec("/usr/bin/pbpaste"))
end

function api.confirm(message)
  -- Tests answer through the environment instead of a dialog.
  if os.getenv("NATIVECAST_CONTROL") then
    return os.getenv("NATIVECAST_CONFIRM") == "yes"
  end
  local script = { "-e", "on run argv", "-e", "display dialog (item 1 of argv)", "-e", "end run", message }
  return select(2, api.exec("/usr/bin/osascript", script)) == 0
end

-- `how` is nil, as a double click in Finder would; "reveal", selected in a Finder window; or
-- "editor", in the default text editor. A test names another program in NATIVECAST_OPEN, which
-- runs in place of `open` and writes its arguments down.
local hows = { reveal = "-R", editor = "-t" }
function api.open(target, how)
  if target:find("^onesearch://") then
    return link(target)
  end
  local args = { target }
  if how then
    table.insert(args, 1, hows[how] or error("cannot open as " .. tostring(how), 0))
  end
  if select(2, api.exec(os.getenv("NATIVECAST_OPEN") or "/usr/bin/open", args)) ~= 0 then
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
