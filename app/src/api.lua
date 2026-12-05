-- The `luacast` API and extension loader, built over the minimal native primitives extensions.rs
-- provides. Runs once in each extension's Lua state.
local name, entry, native = ...
local home = os.getenv("HOME")
local errfile = os.tmpname()

local JSON_NULL = {}
local ESC = { ['"'] = '\\"', ["\\"] = "\\\\", ["\b"] = "\\b", ["\f"] = "\\f", ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t" }

local function encode_str(s)
  return '"' .. s:gsub('[%z\1-\31\\"]', function(c)
    return ESC[c] or string.format("\\u%04x", c:byte())
  end) .. '"'
end

local function json_encode(v, pretty, depth)
  local t = type(v)
  if v == nil or v == JSON_NULL then
    return "null"
  elseif t == "boolean" then
    return v and "true" or "false"
  elseif t == "number" then
    if v ~= v or v == math.huge or v == -math.huge then
      error("cannot encode non-finite number as JSON", 0)
    end
    return math.type(v) == "integer" and string.format("%d", v) or tostring(v)
  elseif t == "string" then
    return encode_str(v)
  elseif t ~= "table" then
    error("cannot encode " .. t .. " as JSON", 0)
  end
  if next(v) == nil then
    return "[]"
  end
  local count, max_i, all_int, all_str = 0, 0, true, true
  for k in pairs(v) do
    count = count + 1
    if math.type(k) == "integer" and k >= 1 then
      if k > max_i then max_i = k end
      all_str = false
    elseif type(k) == "string" then
      all_int = false
    else
      all_int, all_str = false, false
    end
  end
  depth = depth or 0
  local pad = pretty and ("\n" .. string.rep("  ", depth + 1)) or ""
  local close = pretty and ("\n" .. string.rep("  ", depth)) or ""
  local sep = pretty and ("," .. pad) or ","
  if all_int and max_i == count then
    local parts = {}
    for i = 1, count do
      parts[i] = json_encode(v[i], pretty, depth + 1)
    end
    return "[" .. pad .. table.concat(parts, sep) .. close .. "]"
  elseif all_str then
    local keys, parts = {}, {}
    for k in pairs(v) do
      keys[#keys + 1] = k
    end
    table.sort(keys)
    local colon = pretty and ": " or ":"
    for i, k in ipairs(keys) do
      parts[i] = encode_str(k) .. colon .. json_encode(v[k], pretty, depth + 1)
    end
    return "{" .. pad .. table.concat(parts, sep) .. close .. "}"
  end
  error("cannot encode table with mixed or sparse keys as JSON", 0)
end

local UNESC = { ['"'] = '"', ["\\"] = "\\", ["/"] = "/", b = "\b", f = "\f", n = "\n", r = "\r", t = "\t" }

local function json_decode(s, keep_null)
  if type(s) ~= "string" then
    error("expected JSON string", 0)
  end
  local i, len = 1, #s
  local function ws()
    i = s:match("^[ \t\r\n]*()", i)
  end
  local function parse_str()
    i = i + 1
    local out = {}
    while i <= len do
      local j = s:find('[%z\1-\31\\"]', i)
      if not j then
        error("unterminated JSON string", 0)
      end
      if j > i then
        out[#out + 1] = s:sub(i, j - 1)
      end
      local c = s:sub(j, j)
      if c == '"' then
        i = j + 1
        return table.concat(out)
      elseif c == "\\" then
        local e = s:sub(j + 1, j + 1)
        if UNESC[e] then
          out[#out + 1] = UNESC[e]
          i = j + 2
        elseif e == "u" then
          local hex = s:sub(j + 2, j + 5)
          local cp = #hex == 4 and tonumber(hex, 16)
          if not cp then
            error("invalid unicode escape", 0)
          end
          i = j + 6
          if cp >= 0xD800 and cp <= 0xDBFF and s:sub(i, i + 1) == "\\u" then
            local lo = tonumber(s:sub(i + 2, i + 5), 16)
            if lo and lo >= 0xDC00 and lo <= 0xDFFF then
              cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00)
              i = i + 6
            end
          end
          out[#out + 1] = utf8.char(cp)
        else
          error("invalid escape \\" .. e, 0)
        end
      else
        error("unescaped control character in JSON string", 0)
      end
    end
    error("unterminated JSON string", 0)
  end
  local parse
  function parse()
    ws()
    local c = s:sub(i, i)
    if c == '"' then
      return parse_str()
    elseif c == "{" then
      i = i + 1
      local obj = {}
      ws()
      if s:sub(i, i) == "}" then
        i = i + 1
        return obj
      end
      while true do
        ws()
        if s:sub(i, i) ~= '"' then error("expected string key", 0) end
        local k = parse_str()
        ws()
        if s:sub(i, i) ~= ":" then error("expected ':'", 0) end
        i = i + 1
        obj[k] = parse()
        ws()
        local sep = s:sub(i, i)
        if sep == "}" then
          i = i + 1
          return obj
        elseif sep ~= "," then
          error("expected ',' or '}'", 0)
        end
        i = i + 1
      end
    elseif c == "[" then
      i = i + 1
      local arr = {}
      ws()
      if s:sub(i, i) == "]" then
        i = i + 1
        return arr
      end
      while true do
        arr[#arr + 1] = parse()
        ws()
        local sep = s:sub(i, i)
        if sep == "]" then
          i = i + 1
          return arr
        elseif sep ~= "," then
          error("expected ',' or ']'", 0)
        end
        i = i + 1
      end
    elseif s:sub(i, i + 3) == "true" then
      i = i + 4
      return true
    elseif s:sub(i, i + 4) == "false" then
      i = i + 5
      return false
    elseif s:sub(i, i + 3) == "null" then
      i = i + 4
      return keep_null and JSON_NULL or nil
    else
      local num = s:match("^%-?0%.%d+[eE][+-]?%d+", i)
        or s:match("^%-?[1-9]%d*%.%d+[eE][+-]?%d+", i)
        or s:match("^%-?0[eE][+-]?%d+", i)
        or s:match("^%-?[1-9]%d*[eE][+-]?%d+", i)
        or s:match("^%-?0%.%d+", i)
        or s:match("^%-?[1-9]%d*%.%d+", i)
        or s:match("^%-?[1-9]%d*", i)
        or s:match("^%-?0", i)
      if not num then
        error("invalid JSON at byte " .. i, 0)
      end
      i = i + #num
      return tonumber(num)
    end
  end
  local value = parse()
  ws()
  if i <= len then
    error("trailing JSON at byte " .. i, 0)
  end
  return value
end

local XML_ENT = { amp = "&", lt = "<", gt = ">", quot = '"', apos = "'" }
local function xml_unescape(s)
  return (s:gsub("&([^;]+);", function(e)
    if XML_ENT[e] then return XML_ENT[e] end
    if e:sub(1, 2) == "#x" then return utf8.char(tonumber(e:sub(3), 16)) end
    if e:sub(1, 1) == "#" then return utf8.char(tonumber(e:sub(2))) end
    return "&" .. e .. ";"
  end))
end

local function plist_parse(xml)
  local i = xml:find("<plist", 1, true)
  if not i then return nil end
  i = select(2, xml:find(">", i, true)) + 1
  local function skip()
    while true do
      i = xml:match("^%s*()", i)
      if xml:sub(i, i + 3) == "<!--" then
        i = select(2, xml:find("-->", i + 4, true)) + 1
      else
        return
      end
    end
  end
  local function text_until(tag)
    local a, b = xml:find("</" .. tag .. ">", i, true)
    local text = xml_unescape(xml:sub(i, a - 1))
    i = b + 1
    return text
  end
  local parse
  function parse()
    skip()
    local tag, self_close, after = xml:match("^<([%w]+)[^>/]*(/?)>()", i)
    if not tag then return nil end
    i = after
    if tag == "true" then return true end
    if tag == "false" then return false end
    if self_close == "/" then
      return (tag == "dict" or tag == "array") and {} or ""
    end
    if tag == "string" or tag == "date" or tag == "data" then
      return text_until(tag)
    elseif tag == "integer" or tag == "real" then
      return tonumber(text_until(tag))
    elseif tag == "dict" then
      local obj = {}
      while true do
        skip()
        if xml:sub(i, i + 6) == "</dict>" then
          i = i + 7
          return obj
        end
        local _, b = xml:find("^<key>", i)
        i = b + 1
        local k = text_until("key")
        obj[k] = parse()
      end
    elseif tag == "array" then
      local arr = {}
      while true do
        skip()
        if xml:sub(i, i + 7) == "</array>" then
          i = i + 8
          return arr
        end
        arr[#arr + 1] = parse()
      end
    end
  end
  return parse()
end

local function sh_quote(s)
  return "'" .. tostring(s):gsub("'", "'\\''") .. "'"
end

local function exec(prog, args)
  local parts = { sh_quote(prog) }
  for _, a in ipairs(args or {}) do
    parts[#parts + 1] = sh_quote(a)
  end
  local pipe = assert(io.popen(table.concat(parts, " ") .. " </dev/null 2>" .. sh_quote(errfile), "r"))
  local out = pipe:read("a") or ""
  local _, why, code = pipe:close()
  local ef = io.open(errfile, "r")
  local err = ef and ef:read("a") or ""
  if ef then ef:close() end
  return out, why == "exit" and code or nil, err
end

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
  exec = exec,
  http = {
    get = function(url)
      local out, status, err = exec("/usr/bin/curl", {
        "-sS", "-L", "--max-time", "5", "-w", "\n%{http_code}", "--", url,
      })
      if status ~= 0 then
        error(err ~= "" and err or ("curl exited with status " .. tostring(status)), 0)
      end
      local body, code = out:match("^(.*)\n(%d%d%d)$")
      if not code then
        error("invalid http response", 0)
      end
      return body, tonumber(code)
    end,
  },
  json = {
    decode = function(s)
      return json_decode(s, true)
    end,
    encode = function(v)
      return json_encode(v, true)
    end,
  },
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
      local full = expand(path)
      local f = io.open(full, "rb")
      if not f then
        return nil
      end
      local data = f:read("a") or ""
      f:close()
      if data:sub(1, 6) == "bplist" then
        local xml, status = exec("/usr/bin/plutil", { "-convert", "xml1", "-o", "-", full })
        if status ~= 0 then
          return nil
        end
        data = xml
      end
      local ok, parsed = pcall(plist_parse, data)
      return ok and parsed or nil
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
luacast = api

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
  if os.getenv("LUACAST_CONTROL") then
    return os.getenv("LUACAST_CONFIRM") == "yes"
  end
  local script = { "-e", "on run argv", "-e", "display dialog (item 1 of argv)", "-e", "end run", message }
  return select(2, api.exec("/usr/bin/osascript", script)) == 0
end

-- Opens a path or a URL as a double click in Finder would. A test names another program in
-- LUACAST_OPEN, which runs in place of `open` and writes its arguments down.
function api.open(target)
  if target:find("^luacast://") then
    return native.link(target)
  end
  if select(2, api.exec(os.getenv("LUACAST_OPEN") or "/usr/bin/open", { target })) ~= 0 then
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
