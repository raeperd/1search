-- Switch Windows: lists open windows of regular apps and brings the chosen one to the front.

-- A window matches when the text starts its title, a word in its title, or its app name.
local function matches(window, needle)
  local title, app = window.title:lower(), window.app:lower()
  if needle == "" or app:sub(1, #needle) == needle or title:sub(1, #needle) == needle then
    return true
  end
  for word in title:gmatch("[^%s%p]+") do
    if word:sub(1, #needle) == needle then
      return true
    end
  end
  return false
end

local function rows(windows, needle, limit)
  local results = {}
  for _, window in ipairs(windows) do
    if #results >= limit then
      break
    end
    if matches(window, needle) then
      results[#results + 1] = {
        title = window.title ~= "" and window.title or window.app,
        subtitle = "Window · " .. window.app,
        run = function()
          onesearch.window.focus(window.id)
        end,
      }
    end
  end
  return results
end

-- The search hook gets the text without the keyword, so the query hook notes whether it was typed.
local keyword = false

return {
  keyword = "win",
  query = function(q)
    keyword = q == "win" or q:match("^win ") ~= nil
    return q
  end,
  search = function(q)
    local windows = onesearch.window.list()
    local needle = q:lower()
    if keyword then
      -- With no text the frontmost window is left out, so Enter goes to the previous one.
      if needle == "" then
        table.remove(windows, 1)
      end
      return rows(windows, needle, math.huge)
    end
    return utf8.len(q) >= 2 and rows(windows, needle, 5) or {}
  end,
}
