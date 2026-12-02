-- `clip <text>` lists the clipboard history, newest first; Enter copies the entry.

-- The app also runs keyword extensions on plain searches, so remember whether the keyword was typed.
local keyword = "clip"
local keyed = false

local function age(at)
  local seconds = os.time() - at
  if seconds < 60 then
    return "just now"
  elseif seconds < 3600 then
    return seconds // 60 .. "m ago"
  elseif seconds < 86400 then
    return seconds // 3600 .. "h ago"
  end
  return seconds // 86400 .. "d ago"
end

return {
  keyword = keyword,

  query = function(q)
    keyed = q == keyword or q:sub(1, #keyword + 1) == keyword .. " "
  end,

  search = function(q)
    if not keyed then
      return {}
    end
    q = q:lower()
    local rows = {}
    for _, entry in ipairs(onesearch.clipboard.history()) do
      if entry.text:lower():find(q, 1, true) then
        local _, breaks = entry.text:gsub("\n", "")
        local lines = breaks + 1
        rows[#rows + 1] = {
          title = entry.text:match("[^\n]*"),
          subtitle = age(entry.at) .. " · " .. lines .. (lines == 1 and " line" or " lines"),
          copy = entry.text,
        }
      end
    end
    return rows
  end,
}
