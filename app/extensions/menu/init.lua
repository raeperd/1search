-- `menu <text>` lists the frontmost app's menu bar commands whose path contains the text;
-- Enter clicks the chosen one. The menus are read once per search.

-- The app also runs keyword extensions on plain searches, so remember whether the keyword was typed.
local keyword = "menu"
local keyed = false

return {
  keyword = keyword,
  query = function(q)
    keyed = q == keyword or q:sub(1, #keyword + 1) == keyword .. " "
  end,
  search = function(q)
    if not keyed then
      return {}
    end
    local needle = q:lower()
    local rows = {}
    for _, item in ipairs(onesearch.menu.items()) do
      local name = item.path:match("([^>]+)$"):match("^%s*(.-)%s*$")
      if item.path:lower():find(needle, 1, true) then
        rows[#rows + 1] = {
          title = name,
          subtitle = item.shortcut and (item.path .. "  " .. item.shortcut) or item.path,
          -- A match on the item's own name ranks above one on a menu above it.
          score = onesearch.match(q, name) or 30,
          run = function() onesearch.menu.press(item.id) end,
        }
      end
    end
    return rows
  end,
}
