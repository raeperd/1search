-- The `onesearch` API and extension loader, built over the minimal native primitives extensions.rs
-- provides. Runs once in each extension's Lua state.
local name, entry, native = ...
local home = os.getenv("HOME")

local function expand(path)
  if path == "~" then
    return home
  end
  return path:sub(1, 2) == "~/" and home .. path:sub(2) or path
end

-- macOS stores Hangul file names decomposed (NFD); the search text is composed (NFC).
local function nfc(text)
  if not text:find("\225") then
    return text
  end
  local out = {}
  for _, cp in utf8.codes(text) do
    local prev = out[#out]
    if prev and prev >= 0x1100 and prev <= 0x1112 and cp >= 0x1161 and cp <= 0x1175 then
      out[#out] = 0xAC00 + (prev - 0x1100) * 588 + (cp - 0x1161) * 28
    elseif prev and prev >= 0xAC00 and prev <= 0xD7A3 and (prev - 0xAC00) % 28 == 0 and cp >= 0x11A8 and cp <= 0x11C2 then
      out[#out] = prev + (cp - 0x11A7)
    else
      out[#out + 1] = cp
    end
  end
  return utf8.char(table.unpack(out))
end

local api = {
  dir = native.dir,
  sleep = native.sleep,
  exec = native.exec,
  http = { get = native.http_get },
  json = { decode = native.json_decode, encode = native.json_encode },
  clipboard = {
    write = function(t, k)
      native.clipboard(t, k, false)
    end,
  },
  paste = function(t, k)
    native.clipboard(t, k, true)
  end,
  fs = {
    stat = function(path)
      local real, modified, added = native.fs_stat(expand(path))
      if real then
        return { real = real, modified = modified, added = added }
      end
      return nil
    end,
    list = function(dir, order)
      if order and order ~= "newest" then
        error("fs.list cannot order by " .. string.format("%q", order), 0)
      end
      local path = expand(dir)
      local names = native.fs_list(path)
      for at, file in ipairs(names) do
        names[at] = nfc(file)
      end
      table.sort(names)
      if order == "newest" then
        local times, at = {}, {}
        for i, file in ipairs(names) do
          local real, modified = native.fs_stat(path .. "/" .. file)
          times[file], at[file] = real and modified or -math.huge, i
        end
        table.sort(names, function(a, b)
          if times[a] ~= times[b] then
            return times[a] > times[b]
          end
          return at[a] < at[b]
        end)
      end
      return names
    end,
  },
  plist = {
    read = function(path)
      return native.plist_read(expand(path))
    end,
  },
  config = setmetatable({}, {
    __index = function(_, key)
      return native.config_get(key)
    end,
    __newindex = function(_, key, value)
      native.config_set(key, value)
    end,
  }),
}
onesearch = api

local INITIALS = {
  "ㄱ", "ㄲ", "ㄴ", "ㄷ", "ㄸ", "ㄹ", "ㅁ", "ㅂ", "ㅃ", "ㅅ", "ㅆ", "ㅇ", "ㅈ", "ㅉ", "ㅊ", "ㅋ", "ㅌ", "ㅍ", "ㅎ",
}

local function is_alnum(cp)
  return (cp >= 0x30 and cp <= 0x39)
    or (cp >= 0x41 and cp <= 0x5A)
    or (cp >= 0x61 and cp <= 0x7A)
    or (cp >= 0x80 and not (cp >= 0x2000 and cp <= 0x206F) and cp ~= 0x00A0)
end

local function score_spelling(needle, wanted, spelling)
  local lower = spelling:lower()
  if lower == needle then
    return 100
  end
  if lower:sub(1, #needle) == needle then
    return 80
  end
  -- A word starts after anything but a letter, a digit or an apostrophe, and at a change to upper case.
  local starts, initials, prev = {}, {}, 0x20
  for pos, cp in utf8.codes(spelling) do
    local prev_lower = prev >= 0x61 and prev <= 0x7A
    local curr_upper = cp >= 0x41 and cp <= 0x5A
    if (not is_alnum(prev) and prev ~= 0x27 and prev ~= 0x2019) or (prev_lower and curr_upper) then
      starts[#starts + 1] = pos
      if is_alnum(cp) then
        initials[#initials + 1] = utf8.char(cp):lower()
      end
    end
    prev = cp
  end
  -- The text may run on past the word it starts in: `aird` matches `Toggle AirDrop` at `Air`.
  for _, pos in ipairs(starts) do
    if lower:sub(pos, pos + #needle - 1) == needle then
      return 60
    end
  end
  if table.concat(initials):sub(1, #needle) == needle then
    return 50
  end
  if lower:find(needle, 1, true) then
    return 40
  end
  local k = 1
  for _, cp in utf8.codes(lower) do
    if cp == wanted[k] then
      k = k + 1
      if k > #wanted then
        return 20
      end
    end
  end
end

-- The tier of the best match of `query` in `name`, or at the start of a word of one of `phrases`.
-- The letters in order (20) count only when `loose` is true.
function api.match(query, name, phrases, loose)
  local needle = nfc(query):lower()
  local wanted = {}
  for _, cp in utf8.codes(needle) do
    wanted[#wanted + 1] = cp
  end
  local composed = nfc(name)
  local best = score_spelling(needle, wanted, composed)
  -- A Hangul name is also matched by its initial consonants (`카카오톡` -> `ㅋㅋㅇㅌ`).
  if composed:find("[\234-\237]") then
    local parts, changed = {}, false
    for _, cp in utf8.codes(composed) do
      if cp >= 0xAC00 and cp <= 0xD7A3 then
        parts[#parts + 1] = INITIALS[(cp - 0xAC00) // 588 + 1]
        changed = true
      else
        parts[#parts + 1] = utf8.char(cp)
      end
    end
    if changed then
      local s = score_spelling(needle, wanted, table.concat(parts))
      if s and (not best or s > best) then
        best = s
      end
    end
  end
  if (not best or best < 55) and phrases then
    for _, phrase in ipairs(phrases) do
      local lower = phrase:lower():match("^%s*(.*)")
      if lower:sub(1, #needle) == needle then
        best = 55
        break
      end
      for pos in lower:gmatch("%s+()") do
        if lower:sub(pos, pos + #needle - 1) == needle then
          best = 55
          break
        end
      end
      if best == 55 then
        break
      end
    end
  end
  if best and (best > 20 or loose == true) then
    return best
  end
  return nil
end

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
    return native.link(target)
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

-- What Enter and the row actions do, keyed by opaque row id, keeping the last 8 searches runnable
-- so a background `run` search keeps the foreground launcher's rows alive.
local callbacks, buckets, next_id = {}, {}, 0

-- The first of `run`, `url` and `copy` the table has; with none, copying the title.
local function make_action(item, title)
  local url, text = item.url, item.copy or title
  return item.run
    or url and function() api.open(url) end
    or function() api.clipboard.write(text) end
end

-- The rows the extension lists for `query`, as the launcher takes them: a row that names no
-- score gets 50. `keyword` says the extension's keyword was typed, so `query` is the text after it.
local function search(seq, query, keyword)
  local found = module.search(query, {
    keyword = keyword,
    cancelled = function()
      return native.current() ~= seq
    end,
  })
  local bucket, rows = {}, {}
  for at, item in ipairs(type(found) == "table" and found or {}) do
    local title, actions, fns = item.title .. "", {}, {}
    fns[0] = make_action(item, title)
    for n, extra in ipairs(item.actions or {}) do
      actions[n], fns[n] = extra.title .. "", make_action(extra, extra.title)
    end
    next_id = next_id + 1
    callbacks[next_id], bucket[at] = fns, next_id
    local icon = item.icon or default_icon
    rows[at] = {
      source = name,
      id = next_id,
      title = title,
      subtitle = (item.subtitle or "") .. "",
      icon = icon and (icon:sub(1, 1) == "/" and icon or dir .. "/" .. icon),
      actions = actions,
      score = item.score or 50,
    }
  end
  buckets[#buckets + 1] = bucket
  if #buckets > 8 then
    for _, id in ipairs(table.remove(buckets, 1)) do
      callbacks[id] = nil
    end
  end
  return rows
end

-- Calls action `extra` (0 = primary, 1.. = extra actions) of row `id`.
local function run(id, extra)
  local callback = callbacks[id] and callbacks[id][extra]
  if callback then
    callback()
  end
  return callback ~= nil and callback ~= false
end

local handlers = {
  search = module.search and search or function() return {} end,
  query = module.query,
  run = run,
  copied = module.copied,
}
local declared = {
  keyword = module.keyword,
  query = module.query ~= nil,
  empty = module.empty == true,
  copied = module.copied ~= nil,
}
return declared, function(kind, ...)
  if handlers[kind] then
    return handlers[kind](...)
  end
end
