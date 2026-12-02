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

-- The same relative position and size on the display `step` away in onesearch.window.screens().
local function other_display(s, f, step)
  local screens = onesearch.window.screens()
  local index = 1
  for i, screen in ipairs(screens) do
    if screen.x == s.x and screen.y == s.y and screen.w == s.w and screen.h == s.h then index = i end
  end
  local t = screens[(index - 1 + step) % #screens + 1]
  local sx, sy = t.w / s.w, t.h / s.h
  return { x = t.x + floor((f.x - s.x) * sx), y = t.y + floor((f.y - s.y) * sy), w = floor(f.w * sx), h = floor(f.h * sy) }
end

local commands = {
  { "Left Half", "", function(s) return columns(s, 0, 1 / 2) end },
  { "Right Half", "", function(s) return columns(s, 1 / 2, 1) end },
  { "Top Half", "", function(s) return rows(s, 0, 1 / 2) end },
  { "Bottom Half", "", function(s) return rows(s, 1 / 2, 1) end },
  { "Top Left Quarter", "corner", function(s) return rows(columns(s, 0, 1 / 2), 0, 1 / 2) end },
  { "Top Right Quarter", "corner", function(s) return rows(columns(s, 1 / 2, 1), 0, 1 / 2) end },
  { "Bottom Left Quarter", "corner", function(s) return rows(columns(s, 0, 1 / 2), 1 / 2, 1) end },
  { "Bottom Right Quarter", "corner", function(s) return rows(columns(s, 1 / 2, 1), 1 / 2, 1) end },
  { "First Three Fourths", "left", function(s) return span(s, 0, 3 / 4) end },
  { "Last Three Fourths", "right", function(s) return span(s, 1 / 4, 1) end },
  { "First Third", "left", function(s) return span(s, 0, 1 / 3) end },
  { "Center Third", "middle", function(s) return span(s, 1 / 3, 2 / 3) end },
  { "Last Third", "right", function(s) return span(s, 2 / 3, 1) end },
  { "First Two Thirds", "left", function(s) return span(s, 0, 2 / 3) end },
  { "Last Two Thirds", "right", function(s) return span(s, 1 / 3, 1) end },
  { "Maximize", "fill full screen", function(s) return s end },
  { "Almost Maximize", "fill", function(s) return centered(s, floor(s.w * 0.9), floor(s.h * 0.9)) end },
  { "Maximize Height", "fill vertical", function(s, f) return nudge(s, { x = f.x, y = s.y, w = f.w, h = s.h }, 0, 0) end },
  { "Maximize Width", "fill horizontal", function(s, f) return nudge(s, { x = s.x, y = f.y, w = s.w, h = f.h }, 0, 0) end },
  {
    "Reasonable Size", "resize",
    function(s) return centered(s, math.min(1025, floor(s.w * 0.6)), math.min(900, floor(s.h * 0.6))) end,
  },
  { "Center", "middle", function(s, f) return centered(s, math.min(f.w, s.w), math.min(f.h, s.h)) end },
  { "Center Half", "middle", function(s) return span(s, 1 / 4, 3 / 4) end },
  { "Center Two Thirds", "middle", function(s) return span(s, 1 / 6, 5 / 6) end },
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

local function apply(layout)
  local window = onesearch.window.frontmost()
  local new = window and layout(onesearch.window.screen(), window)
  if new and onesearch.window.set_frame(new.x, new.y, new.w, new.h) then
    onesearch.store.set("restore", { app = window.app, x = window.x, y = window.y, w = window.w, h = window.h })
  end
end

-- Each command's search words from every word on, so a phrase such as "full screen" matches as typed.
local words = {}
for i, command in ipairs(commands) do
  words[i] = {}
  for start in command[2]:gmatch("()%S+") do words[i][#words[i] + 1] = command[2]:sub(start) end
end

return {
  search = function(q)
    local text = q:match("^%s*(.-)%s*$")
    if #text < 2 then return {} end
    -- The best 6; equal scores keep the table's order.
    local rows = {}
    for i, command in ipairs(commands) do
      local score = onesearch.match(text, command[1], words[i])
      if score then
        rows[#rows + 1] = {
          title = command[1], subtitle = "Window", score = score, order = i, run = function() apply(command[3]) end,
        }
      end
    end
    table.sort(rows, function(a, b) return a.score > b.score or a.score == b.score and a.order < b.order end)
    return { table.unpack(rows, 1, math.min(#rows, 6)) }
  end,
}
