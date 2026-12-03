-- `clip <text>` lists the clipboard history, pinned entries first, then newest first;
-- Enter pastes the entry into the app in front: text as text, files as files, an image as an image.

local color = require("color")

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
  keyword = "clip",

  search = function(q, ctx)
    -- The app also runs keyword extensions on plain searches; the history is listed only for `clip`.
    if not ctx.keyword then
      return {}
    end
    q = q:lower()
    -- `clip text …`, `clip file …` or `clip image …` lists only that kind.
    local word, rest = q:match("^(%a+)$"), ""
    if not word then
      word, rest = q:match("^(%a+)%s+(.*)$")
    end
    local kind = (word == "text" or word == "file" or word == "image") and word or nil
    if kind then
      q = rest
    end
    local rows = {}
    -- A colour's swatch is a one-colour SVG in the history's folder, kept while an entry has the colour.
    local swatches, kept = onesearch.dir .. "/clipboard/colors/", {}
    for _, entry in ipairs(onesearch.clipboard.history()) do
      local lines = select(2, entry.text:gsub("\n", "")) + 1
      local first = entry.text:match("[^\n]*")
      -- An image is searched by its title, not by the path of its file.
      local title, subtitle, searched = first, lines .. (lines == 1 and " line" or " lines"), entry.text
      if entry.kind == "file" then
        title = lines == 1 and first:match("[^/]+$") or lines .. " files"
        subtitle = first:match("^(.*)/[^/]+$")
      elseif entry.kind == "image" then
        title = "Image " .. entry.size.width .. "×" .. entry.size.height
        subtitle, searched = "", title
      end
      local icon = entry.kind == "image" and entry.text or nil
      local r, g, b, notation = color.parse(entry.text)
      local notations = r and color.notations(r, g, b)
      if notations then
        local others = {}
        for _, name in ipairs({ "hex", "rgb", "hsl" }) do
          if name ~= notation then
            others[#others + 1] = notations[name]
          end
        end
        subtitle = table.concat(others, " · ")
        kept[notations.hex:sub(2) .. ".svg"] = true
        icon = swatches .. notations.hex:sub(2) .. ".svg"
      end
      if (not kind or entry.kind == kind) and searched:lower():find(q, 1, true) then
        if notations then
          local svg = '<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16">'
            .. '<rect width="16" height="16" rx="3" fill="%s"/></svg>'
          local file = io.open(icon, "w")
          if not file then
            onesearch.exec("/bin/mkdir", { "-p", swatches })
            file = assert(io.open(icon, "w"))
          end
          file:write(svg:format(notations.hex))
          file:close()
        end
        rows[#rows + 1] = {
          title = title,
          subtitle = (entry.pinned and "Pinned · " or "") .. age(entry.at) .. (subtitle ~= "" and " · " .. subtitle or ""),
          icon = icon,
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
                if entry.kind == "image" then
                  -- An image has no text, so it pastes as an image.
                  onesearch.clipboard.paste(entry)
                else
                  onesearch.paste(entry.text:gsub("\r\n?", "\n"):match("^%s*(.-)%s*$"))
                end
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
    for _, name in ipairs(onesearch.fs.list(swatches)) do
      if not kept[name] then
        os.remove(swatches .. name)
      end
    end
    return rows
  end,
}
