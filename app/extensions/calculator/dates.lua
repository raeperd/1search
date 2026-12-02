-- Date arithmetic, day counts and Unix time, in the Mac's own time zone. A date is kept as noon
-- on its day, so daylight-saving shifts never move it to another day.

local months = {}
for i, name in ipairs({ "january", "february", "march", "april", "may", "june", "july", "august",
  "september", "october", "november", "december" }) do
  months[name], months[name:sub(1, 3)] = i, i
end

local function noon(year, month, day) return os.time({ year = year, month = month, day = day, hour = 12 }) end

local function today()
  local now = os.date("*t")
  return noon(now.year, now.month, now.day)
end

-- Moves a date by whole days, weeks, months or years. A month or year keeps the day when the
-- target month has it and takes the month's last day otherwise: 31 January + 1 month is 28 February.
local function shift(date, amount, unit)
  local t = os.date("*t", date)
  if unit == "day" or unit == "week" then return noon(t.year, t.month, t.day + amount * (unit == "week" and 7 or 1)) end
  local month = t.month + amount * (unit == "year" and 12 or 1)
  local last = os.date("*t", noon(t.year, month + 1, 0)).day
  return noon(t.year, month, math.min(t.day, last))
end

-- A date and whether the text names its year, or nil: `today`, `2026-03-01`, `25 dec`, `dec 25 2027`.
local function parse(text)
  if text == "today" then return today(), true end
  if text == "tomorrow" then return shift(today(), 1, "day"), true end
  if text == "yesterday" then return shift(today(), -1, "day"), true end
  local y, m, d = text:match("^(%d%d%d%d)%-(%d%d?)%-(%d%d?)$")
  if y then return noon(tonumber(y), tonumber(m), tonumber(d)), true end
  local name
  d, name, y = text:match("^(%d%d?)%s*(%a+)%s*(%d*)$")
  if not d then name, d, y = text:match("^(%a+)%s*(%d%d?),?%s*(%d*)$") end
  m = name and months[name]
  if not m then return nil end
  if y == "" then return noon(os.date("*t").year, m, tonumber(d)), false end
  return noon(tonumber(y), m, tonumber(d)), true
end

local function show(date) return os.date("%A, ", date) .. tonumber(os.date("%d", date)) .. os.date(" %B %Y", date) end

local function days(from, to)
  local n = math.floor(os.difftime(to, from) / 86400 + 0.5)
  return n == 1 and "1 day" or n .. " days"
end

-- `today + 3 weeks - 2 days`: a date, then any number of shifts.
local function arithmetic(text)
  for i in text:gmatch("()[%+%-]") do
    local date = parse((text:sub(1, i - 1):gsub("%s+$", "")))
    local rest = text:sub(i)
    local ops = "([%+%-])%s*(%d+)%s*(%a+)%s*"
    if date and rest:gsub(ops, ""):match("^%s*$") then
      for sign, amount, unit in rest:gmatch(ops) do
        unit = unit:gsub("s$", "")
        if not (unit == "day" or unit == "week" or unit == "month" or unit == "year") then return nil end
        date = shift(date, sign == "-" and -tonumber(amount) or tonumber(amount), unit)
      end
      return date
    end
  end
end

-- The answer and its subtitle, or nil.
return function(text)
  local q = text:lower():gsub("^%s+", ""):gsub("%s+$", "")
  if q == "unix now" then return tostring(os.time()), "Unix time now" end
  if q:match("^%d+$") and #q >= 9 and #q <= 10 then
    local t = tonumber(q)
    return show(t) .. os.date(" %H:%M", t), "Unix time " .. q .. " · " .. os.date("!%Y-%m-%d %H:%M UTC", t)
  end
  local target = q:match("^days%s+until%s+(.+)$")
  if target then
    local date, has_year = parse(target)
    if not date then return nil end
    if not has_year and date < today() then date = shift(date, 1, "year") end
    return days(today(), date), "Days until " .. show(date)
  end
  local a, b = q:match("^days%s+between%s+(.-)%s+and%s+(.+)$")
  if a then
    local from, to = parse(a), parse(b)
    if not (from and to) then return nil end
    return days(from, to), "Days between " .. show(from) .. " and " .. show(to)
  end
  local date = arithmetic(q)
  if date then return show(date), (text:gsub("^%s+", ""):gsub("%s+$", "")) end
end
