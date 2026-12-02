-- Window commands: move and resize the frontmost app's focused window on the display it is on.
-- Each layout takes the display's usable area `s` and the window `f` (frame and app) and returns the
-- new frame, or nil to leave the window where it is.

local floor = math.floor

-- The part of `s` from fraction a to b of its width, at full height; edges are rounded so thirds meet.
local function columns(s, a, b)
  local left, right = s.x + floor(s.w * a + 0.5), s.x + floor(s.w * b + 0.5)
  return { x = left, y = s.y, w = right - left, h = s.h }
end

local function rows(s, a, b)
  local top, bottom = s.y + floor(s.h * a + 0.5), s.y + floor(s.h * b + 0.5)
  return { x = s.x, y = top, w = s.w, h = bottom - top }
end

-- Thirds and fourths run across a landscape display and down a portrait one.
local function span(s, a, b)
  if s.h > s.w then return rows(s, a, b) end
  return columns(s, a, b)
end

-- `f` moved by (dx, dy) and kept whole on the screen.
local function nudge(s, f, dx, dy)
  local x = math.max(s.x, math.min(s.x + s.w - f.w, f.x + dx))
  local y = math.max(s.y, math.min(s.y + s.h - f.h, f.y + dy))
  return { x = x, y = y, w = f.w, h = f.h }
end

local function centered(s, w, h)
  return { x = s.x + floor((s.w - w) / 2), y = s.y + floor((s.h - h) / 2), w = w, h = h }
end

-- Grows or shrinks by `step` times 5% of the screen, about the window's centre, kept on the screen.
local function resize(s, f, step)
  local w = math.max(200, math.min(s.w, f.w + step * floor(s.w * 0.05)))
  local h = math.max(150, math.min(s.h, f.h + step * floor(s.h * 0.05)))
  local x = math.max(s.x, math.min(s.x + s.w - w, f.x + floor((f.w - w) / 2)))
  local y = math.max(s.y, math.min(s.y + s.h - h, f.y + floor((f.h - h) / 2)))
  return { x = x, y = y, w = w, h = h }
end

-- The display `step` away from `s` in onesearch.window.screens(), wrapping around.
local function next_screen(s, step)
  local screens = onesearch.window.screens()
  local index = 1
  for i, screen in ipairs(screens) do
    if screen.x == s.x and screen.y == s.y and screen.w == s.w and screen.h == s.h then index = i end
  end
  return screens[(index - 1 + step) % #screens + 1]
end

-- The same relative position and size on the display `step` away.
local function other_display(s, f, step)
  local t = next_screen(s, step)
  local sx, sy = t.w / s.w, t.h / s.h
  return { x = t.x + floor((f.x - s.x) * sx), y = t.y + floor((f.y - s.y) * sy), w = floor(f.w * sx), h = floor(f.h * sy) }
end

-- config.json as of the last search: window_gap, window_cycling and window_sizes.
local config = {}

-- A tiled layout, with `window_gap` around it: the full gap at the screen's border, half of it
-- between two windows (rounded down on the left and top, up on the right and bottom, so two
-- neighbours are one gap apart).
local function tile(layout)
  return function(s, f)
    local r, g = layout(s, f), config.window_gap or 0
    local left = r.x <= s.x and g or floor(g / 2)
    local top = r.y <= s.y and g or floor(g / 2)
    local right = r.x + r.w >= s.x + s.w and g or g - floor(g / 2)
    local bottom = r.y + r.h >= s.y + s.h and g or g - floor(g / 2)
    return { x = r.x + left, y = r.y + top, w = r.w - left - right, h = r.h - top - bottom }
  end
end

local function near(a, b)
  return math.abs(a.x - b.x) <= 2 and math.abs(a.y - b.y) <= 2 and math.abs(a.w - b.w) <= 2 and math.abs(a.h - b.h) <= 2
end

-- A half that `place(s, fraction)` lays out. Run twice in a row on a window already there, `window_cycling`
-- "sizes" steps it through 1/3, 2/3 and back to 1/2; "displays" moves it to the same half of the
-- next display.
local function half(place)
  local at = function(fraction) return tile(function(s) return place(s, fraction) end) end
  return function(s, f, again)
    if not again then
      return at(1 / 2)(s)
    elseif config.window_cycling == "sizes" then
      local fractions = { 1 / 2, 1 / 3, 2 / 3 }
      for i, fraction in ipairs(fractions) do
        if near(f, at(fraction)(s)) then return at(fractions[i % #fractions + 1])(s) end
      end
    elseif config.window_cycling == "displays" and near(f, at(1 / 2)(s)) then
      return at(1 / 2)(next_screen(s, 1))
    end
    return at(1 / 2)(s)
  end
end

-- A custom size from `window_sizes`: width and height in points or "<n>%" of the screen, at one of
-- the nine cells named by `top`/`bottom` and `left`/`right`, or `center`.
local function custom(size)
  local function length(value, total)
    local percent = tostring(value):match("^([%d.]+)%%$")
    return math.min(total, floor(percent and total * tonumber(percent) / 100 or tonumber(value)))
  end
  local position = size.position or "center"
  local px = position:find("left") and 0 or position:find("right") and 1 or 0.5
  local py = position:find("top") and 0 or position:find("bottom") and 1 or 0.5
  return function(s)
    local w, h = length(size.width, s.w), length(size.height, s.h)
    return { x = s.x + floor((s.w - w) * px), y = s.y + floor((s.h - h) * py), w = w, h = h }
  end
end

local commands = {
  { "Left Half", "", half(function(s, a) return columns(s, 0, a) end) },
  { "Right Half", "", half(function(s, a) return columns(s, 1 - a, 1) end) },
  { "Top Half", "", half(function(s, a) return rows(s, 0, a) end) },
  { "Bottom Half", "", half(function(s, a) return rows(s, 1 - a, 1) end) },
  { "Top Left Quarter", "corner", tile(function(s) return rows(columns(s, 0, 1 / 2), 0, 1 / 2) end) },
  { "Top Right Quarter", "corner", tile(function(s) return rows(columns(s, 1 / 2, 1), 0, 1 / 2) end) },
  { "Bottom Left Quarter", "corner", tile(function(s) return rows(columns(s, 0, 1 / 2), 1 / 2, 1) end) },
  { "Bottom Right Quarter", "corner", tile(function(s) return rows(columns(s, 1 / 2, 1), 1 / 2, 1) end) },
  { "First Three Fourths", "left", tile(function(s) return span(s, 0, 3 / 4) end) },
  { "Last Three Fourths", "right", tile(function(s) return span(s, 1 / 4, 1) end) },
  { "First Third", "left", tile(function(s) return span(s, 0, 1 / 3) end) },
  { "Center Third", "middle", tile(function(s) return span(s, 1 / 3, 2 / 3) end) },
  { "Last Third", "right", tile(function(s) return span(s, 2 / 3, 1) end) },
  { "First Two Thirds", "left", tile(function(s) return span(s, 0, 2 / 3) end) },
  { "Last Two Thirds", "right", tile(function(s) return span(s, 1 / 3, 1) end) },
  { "Maximize", "fill full screen", tile(function(s) return s end) },
  { "Almost Maximize", "fill", function(s) return centered(s, floor(s.w * 0.9), floor(s.h * 0.9)) end },
  { "Maximize Height", "fill vertical", function(s, f) return nudge(s, { x = f.x, y = s.y, w = f.w, h = s.h }, 0, 0) end },
  { "Maximize Width", "fill horizontal", function(s, f) return nudge(s, { x = s.x, y = f.y, w = s.w, h = f.h }, 0, 0) end },
  {
    "Reasonable Size", "resize",
    function(s) return centered(s, math.min(1025, floor(s.w * 0.6)), math.min(900, floor(s.h * 0.6))) end,
  },
  { "Center", "middle", function(s, f) return centered(s, math.min(f.w, s.w), math.min(f.h, s.h)) end },
  { "Center Half", "middle", tile(function(s) return span(s, 1 / 4, 3 / 4) end) },
  { "Center Two Thirds", "middle", tile(function(s) return span(s, 1 / 6, 5 / 6) end) },
  { "Make Larger", "bigger grow resize", function(s, f) return resize(s, f, 1) end },
  { "Make Smaller", "shrink resize", function(s, f) return resize(s, f, -1) end },
  -- Moves go a tenth of the screen per step and never off it; edges keep the size.
  { "Move Left", "nudge", function(s, f) return nudge(s, f, -floor(s.w / 10), 0) end },
  { "Move Right", "nudge", function(s, f) return nudge(s, f, floor(s.w / 10), 0) end },
  { "Move Up", "nudge", function(s, f) return nudge(s, f, 0, -floor(s.h / 10)) end },
  { "Move Down", "nudge", function(s, f) return nudge(s, f, 0, floor(s.h / 10)) end },
  { "Move to Left Edge", "", function(s, f) return nudge(s, f, s.x - f.x, 0) end },
  { "Move to Right Edge", "", function(s, f) return nudge(s, f, s.x + s.w - f.x - f.w, 0) end },
  { "Move to Top Edge", "", function(s, f) return nudge(s, f, 0, s.y - f.y) end },
  { "Move to Bottom Edge", "", function(s, f) return nudge(s, f, 0, s.y + s.h - f.y - f.h) end },
  { "Move to Next Display", "screen monitor", function(s, f) return other_display(s, f, 1) end },
  { "Move to Previous Display", "screen monitor", function(s, f) return other_display(s, f, -1) end },
  -- Presses the app's own Enter/Exit Full Screen menu item and returns no frame, so the Restore
  -- point stays.
  {
    "Toggle Fullscreen", "full screen",
    function()
      for _, item in ipairs(onesearch.menu.items()) do
        if item.path:match(" > Enter Full Screen$") or item.path:match(" > Exit Full Screen$") then
          onesearch.menu.press(item.id)
          return
        end
      end
    end,
  },
  {
    "Restore Window", "undo",
    function(_, f)
      local saved = onesearch.store.get("restore")
      if saved and saved.app == f.app then return saved end
    end,
  },
}

-- Runs a command's layout on the frontmost window. `again` tells the layout this command was also
-- the last one run, which cycling needs.
local function apply(name, layout)
  local window = onesearch.window.frontmost()
  local again = onesearch.store.get("last") == name
  onesearch.store.set("last", name)
  local new = window and layout(onesearch.window.screen(), window, again)
  if new and onesearch.window.set_frame(new.x, new.y, new.w, new.h) then
    onesearch.store.set("restore", { app = window.app, x = window.x, y = window.y, w = window.w, h = window.h })
  end
end

-- Search words from every word on, so a phrase such as "full screen" matches as typed.
for _, command in ipairs(commands) do
  command.words = {}
  for start in command[2]:gmatch("()%S+") do command.words[#command.words + 1] = command[2]:sub(start) end
end

return {
  search = function(q)
    local text = q:match("^%s*(.-)%s*$")
    if #text < 2 then return {} end
    local ok, read = pcall(onesearch.json.decode, onesearch.fs.read(onesearch.dir .. "/config.json") or "{}")
    config = ok and type(read) == "table" and read or {}
    local list = { table.unpack(commands) }
    for _, size in ipairs(type(config.window_sizes) == "table" and config.window_sizes or {}) do
      list[#list + 1] = { size.name, "", custom(size), words = {} }
    end
    -- The best 6; equal scores keep the table's order.
    local rows = {}
    for i, command in ipairs(list) do
      local score = onesearch.match(text, command[1], command.words)
      if score then
        rows[#rows + 1] = {
          title = command[1], subtitle = "Window", score = score, order = i, run = function() apply(command[1], command[3]) end,
        }
      end
    end
    table.sort(rows, function(a, b) return a.score > b.score or a.score == b.score and a.order < b.order end)
    return { table.unpack(rows, 1, math.min(#rows, 6)) }
  end,
}
