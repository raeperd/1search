-- Window commands: move and resize the frontmost app's focused window on the display it is on.
-- Each layout takes the display's usable area `s` and the window's frame `w` and returns the new frame.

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
  { "First Third", "left", function(s) return columns(s, 0, 1 / 3) end },
  { "Center Third", "middle", function(s) return columns(s, 1 / 3, 2 / 3) end },
  { "Last Third", "right", function(s) return columns(s, 2 / 3, 1) end },
  { "First Two Thirds", "left", function(s) return columns(s, 0, 2 / 3) end },
  { "Last Two Thirds", "right", function(s) return columns(s, 1 / 3, 1) end },
  { "Maximize", "fill full screen", function(s) return s end },
  { "Almost Maximize", "fill", function(s) return centered(s, floor(s.w * 0.9), floor(s.h * 0.9)) end },
  {
    "Reasonable Size", "resize",
    function(s) return centered(s, math.min(1025, floor(s.w * 0.6)), math.min(900, floor(s.h * 0.6))) end,
  },
  { "Center", "middle", function(s, f) return centered(s, math.min(f.w, s.w), math.min(f.h, s.h)) end },
  { "Center Half", "middle", function(s) return columns(s, 1 / 4, 3 / 4) end },
  { "Make Larger", "bigger grow resize", function(s, f) return resize(s, f, 1) end },
  { "Make Smaller", "shrink resize", function(s, f) return resize(s, f, -1) end },
  { "Move to Next Display", "screen monitor", function(s, f) return other_display(s, f, 1) end },
  { "Move to Previous Display", "screen monitor", function(s, f) return other_display(s, f, -1) end },
  { "Restore Window", "undo", false },
}

local function apply(layout)
  local window = onesearch.window.frontmost()
  if not window then return end
  local frame = { x = window.x, y = window.y, w = window.w, h = window.h }
  if not layout then
    local saved = onesearch.store.get("restore")
    if saved and saved.app == window.app then
      onesearch.window.set_frame(saved.x, saved.y, saved.w, saved.h)
    end
    return
  end
  local new = layout(onesearch.window.screen(), frame)
  if onesearch.window.set_frame(new.x, new.y, new.w, new.h) then
    frame.app = window.app
    onesearch.store.set("restore", frame)
  end
end

-- 1 when the name starts with the text, 2 when one of its words or search words does, nil otherwise.
local function rank(command, text)
  local name = command[1]:lower()
  if name:sub(1, #text) == text then return 1 end
  for word in (name .. " " .. command[2]):gmatch("%S+") do
    if word:sub(1, #text) == text then return 2 end
  end
end

return {
  search = function(q)
    local text = q:lower():gsub("^%s+", ""):gsub("%s+$", "")
    if #text < 2 then return {} end
    local found = {}
    for i, command in ipairs(commands) do
      local r = rank(command, text)
      if r then found[#found + 1] = { rank = r, index = i, command = command } end
    end
    table.sort(found, function(a, b)
      if a.rank ~= b.rank then return a.rank < b.rank end
      return a.index < b.index
    end)
    local results = {}
    for i = 1, math.min(6, #found) do
      local command = found[i].command
      results[i] = { title = command[1], subtitle = "Window", run = function() apply(command[3]) end }
    end
    return results
  end,
}
