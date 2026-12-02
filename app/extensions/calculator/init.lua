-- Answers arithmetic, percent phrases, unit and currency conversions, dates and time zones as you type.
-- Text that is not a calculation returns nothing, so app searches stay untouched.

local units = {
  mm = { "length", 0.001 }, cm = { "length", 0.01 }, m = { "length", 1 }, km = { "length", 1000 },
  ["in"] = { "length", 0.0254 }, ft = { "length", 0.3048 }, yd = { "length", 0.9144 }, mi = { "length", 1609.344 },
  g = { "mass", 1 }, kg = { "mass", 1000 }, oz = { "mass", 28.349523125 }, lb = { "mass", 453.59237 },
  b = { "data", 1 }, kb = { "data", 1e3 }, mb = { "data", 1e6 }, gb = { "data", 1e9 }, tb = { "data", 1e12 },
  s = { "time", 1 }, min = { "time", 60 }, h = { "time", 3600 }, day = { "time", 86400 },
  c = { "temperature" }, f = { "temperature" }, k = { "temperature" },
}

local to_kelvin = {
  c = function(v) return v + 273.15 end,
  f = function(v) return (v - 32) * 5 / 9 + 273.15 end,
  k = function(v) return v end,
}
local from_kelvin = {
  c = function(v) return v - 273.15 end,
  f = function(v) return (v - 273.15) * 9 / 5 + 32 end,
  k = function(v) return v end,
}

local settings = require("settings")
local currency = require("currency")
local dates = require("dates")
local timezones = require("timezones")

local constants = { pi = math.pi, e = math.exp(1) }

local functions = {
  sqrt = math.sqrt, abs = math.abs, floor = math.floor, ceil = math.ceil,
  round = function(v) return math.floor(v + 0.5) end,
  min = math.min, max = math.max,
  sin = math.sin, cos = math.cos, tan = math.tan,
  log = function(v) return math.log(v, 10) end,
  ln = math.log,
}

-- Splits text into numbers, names and operators; nil when anything else appears.
local function tokenize(text)
  text = text:gsub("×", "*")
  local tokens, i = {}, 1
  while i <= #text do
    local c = text:sub(i, i)
    local number = text:match("^%d*%.?%d+", i)
    local name = text:match("^%a+", i)
    if c:match("%s") then
      i = i + 1
    elseif number then
      tokens[#tokens + 1] = { kind = "number", value = tonumber(number) + 0.0, text = number }
      i = i + #number
    elseif name then
      name = name:lower()
      if name == "x" or name == "of" then
        tokens[#tokens + 1] = { kind = "op", text = name == "x" and "*" or "of" }
      else
        tokens[#tokens + 1] = { kind = "name", text = name }
      end
      i = i + #name
    elseif c:match("[%+%-%*/%^%%%(%),]") then
      tokens[#tokens + 1] = { kind = "op", text = c }
      i = i + 1
    else
      return nil
    end
  end
  -- A `%` that no value follows is a percentage, otherwise it is the remainder.
  for j, token in ipairs(tokens) do
    local next = tokens[j + 1]
    if token.text == "%" and not (next and (next.kind ~= "op" or next.text == "(")) then
      token.kind = "percent"
    end
  end
  return tokens
end

-- A recursive-descent parser. Each level returns a number and whether it is a percentage.
local function evaluate(tokens)
  local pos = 1
  local function peek() return tokens[pos] end
  local function is(text) return tokens[pos] and tokens[pos].text == text end
  local function take(text)
    if not is(text) then error("expected " .. text, 0) end
    pos = pos + 1
  end
  local expression

  local function primary()
    local token = peek()
    if not token then error("unexpected end", 0) end
    pos = pos + 1
    if token.kind == "number" then return token.value end
    if token.text == "(" then
      local v = expression()
      take(")")
      return v
    end
    if token.kind == "name" and constants[token.text] then return constants[token.text] end
    if token.kind == "name" and functions[token.text] then
      take("(")
      local args = { expression() }
      while is(",") do
        take(",")
        args[#args + 1] = expression()
      end
      take(")")
      return functions[token.text](table.unpack(args))
    end
    error("unexpected " .. token.text, 0)
  end

  local function unary()
    if is("-") then
      take("-")
      return -unary()
    end
    if is("+") then take("+") end
    local v = primary()
    if is("^") then
      take("^")
      return v ^ unary()
    end
    return v
  end

  local function percent()
    local v = unary()
    if peek() and peek().kind == "percent" then
      take("%")
      return v / 100, true
    end
    return v, false
  end

  local function term()
    local v, pct = percent()
    while is("*") or is("/") or is("%") or is("of") do
      local op = peek().text
      pos = pos + 1
      local r = percent()
      if op == "*" or op == "of" then v = v * r
      elseif op == "/" then v = v / r
      else v = math.fmod(v, r) end
      pct = false
    end
    return v, pct
  end

  function expression()
    local v = term()
    while is("+") or is("-") do
      local op = peek().text
      pos = pos + 1
      local r, pct = term()
      if pct then r = v * r end
      v = op == "+" and v + r or v - r
    end
    return v
  end

  local ok, v = pcall(expression)
  if not ok or pos <= #tokens then return nil end
  return v
end

-- Rebuilds the expression with one space around binary operators.
local function normalise(tokens)
  local out, prev = {}, nil
  for _, token in ipairs(tokens) do
    local t = token.text
    local after_value = prev and (prev.kind ~= "op" or prev.text == ")")
    if t == "*" then t = "×" end
    if t == "(" or t == ")" or token.kind == "percent" then
      out[#out + 1] = t
    elseif token.text == "," then
      out[#out + 1] = ", "
    elseif token.kind == "op" and after_value then
      out[#out + 1] = " " .. t .. " "
    else
      out[#out + 1] = t
    end
    prev = token
  end
  return table.concat(out)
end

-- The value of an expression and its tidied text, or nil.
local function amount(text)
  local tokens = tokenize(text)
  local v = tokens and evaluate(tokens)
  if v then return v, normalise(tokens) end
end

local function convert(text)
  local expression, from, word, to = text:match("^(.-)%s*(%a+)%s+(%a+)%s+(%a+)%s*$")
  if not expression or (word:lower() ~= "to" and word:lower() ~= "in") then return nil end
  from, to = from:lower(), to:lower()
  local a, b = units[from], units[to]
  if not (a and b and a[1] == b[1]) then return nil end
  local v, tidied = amount(expression)
  if not v then return nil end
  local result = a[1] == "temperature" and from_kelvin[to](to_kelvin[from](v)) or v * a[2] / b[2]
  return result, tidied .. " " .. from .. " to " .. to, to
end

local function calculate(text)
  local result, expression, unit = convert(text)
  if result then return result, expression, unit end
  local tokens = tokenize(text)
  -- A lone number or word is a search, not a calculation.
  if not tokens or #tokens < 2 then return nil end
  return evaluate(tokens), normalise(tokens)
end

-- An answer row. Enter copies the answer and adds it to the history, newest first, 50 at most.
local function answer_row(answer, subtitle)
  -- A direct answer to the typed text ranks above every name match.
  return { title = answer, subtitle = subtitle, score = 150, run = function()
    onesearch.clipboard.write(answer)
    local history = onesearch.store.get("history") or {}
    -- A currency subtitle's rates age is only true now, so the history leaves it out.
    table.insert(history, 1, { answer = answer, expression = (subtitle:gsub(" · rates .*$", "")) })
    history[51] = nil
    onesearch.store.set("history", history)
  end }
end

return {
  keyword = "calc",
  search = function(q)
    -- `calc` alone lists the history; Enter copies an entry's answer again.
    if q == "" then
      local rows = {}
      for _, entry in ipairs(onesearch.store.get("history") or {}) do
        rows[#rows + 1] = { title = entry.answer, subtitle = entry.expression, copy = entry.answer }
      end
      return rows
    end
    local result, expression, unit = calculate(q)
    if not result then
      local answer, subtitle = dates(q)
      if not answer then answer, subtitle = timezones(q) end
      if not answer then answer, subtitle = currency(q, amount) end
      if answer then return { answer_row(answer, subtitle) } end
    end
    if not result or result ~= result or result == math.huge or result == -math.huge then return {} end
    local answer = settings.format_number((string.format("%.10g", result):gsub("^%-0$", "0")))
    if unit then answer = answer .. " " .. unit end
    return { answer_row(answer, expression) }
  end,
}
