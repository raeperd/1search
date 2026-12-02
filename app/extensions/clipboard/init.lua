-- `clip <text>` lists the clipboard history, pinned entries first, then newest first;
-- Enter pastes the entry into the app in front: text as text, files as files.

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
    -- `clip text …` or `clip file …` lists only that kind.
    local word, rest = q:match("^(%a+)$"), ""
    if not word then
      word, rest = q:match("^(%a+)%s+(.*)$")
    end
    local kind = (word == "text" or word == "file") and word or nil
    if kind then
      q = rest
    end
    local rows = {}
    for _, entry in ipairs(onesearch.clipboard.history()) do
      if (not kind or entry.kind == kind) and entry.text:lower():find(q, 1, true) then
        local lines = select(2, entry.text:gsub("\n", "")) + 1
        local first = entry.text:match("[^\n]*")
        local title, subtitle = first, lines .. (lines == 1 and " line" or " lines")
        if entry.kind == "file" then
          title = lines == 1 and first:match("[^/]+$") or lines .. " files"
          subtitle = first:match("^(.*)/[^/]+$")
        end
        rows[#rows + 1] = {
          title = title,
          subtitle = (entry.pinned and "Pinned · " or "") .. age(entry.at) .. " · " .. subtitle,
          run = function()
            onesearch.clipboard.paste(entry)
          end,
          actions = {
            {
              title = "Copy to Clipboard",
              run = function()
                onesearch.clipboard.copy(entry)
              end,
            },
            {
              title = "Paste as Plain Text",
              run = function()
                onesearch.paste(entry.text:gsub("\r\n?", "\n"):match("^%s*(.-)%s*$"))
              end,
            },
            {
              title = entry.pinned and "Unpin" or "Pin",
              run = function()
                onesearch.clipboard.pin(entry.text, not entry.pinned)
              end,
            },
            {
              title = "Delete Entry",
              run = function()
                onesearch.clipboard.forget(entry.text)
              end,
            },
          },
        }
      end
    end
    return rows
  end,
}
