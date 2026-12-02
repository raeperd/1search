-- Apple Shortcuts: the shortcuts from the Shortcuts app, run with Enter.
local names, read_at = {}, nil

local function row(name)
  return {
    title = name,
    subtitle = "Shortcut",
    run = function() onesearch.exec("/usr/bin/shortcuts", { "run", name }) end,
  }
end

return {
  keyword = "shortcut",
  search = function(q)
    -- Read the library again once the copy is older than 30 seconds.
    if not read_at or os.time() - read_at >= 30 then
      names = {}
      for name in onesearch.exec("/usr/bin/shortcuts", { "list" }):gmatch("[^\n]+") do
        names[#names + 1] = name
      end
      read_at = os.time()
    end
    -- Without the keyword the extension sees every query, so a single character is too broad.
    -- Counts characters, not the bytes of a multi-byte one.
    if q ~= "" and select(2, q:gsub("[^\128-\191]", "")) < 2 then
      return {}
    end
    -- Name prefix, then word prefix, then anywhere. Empty text matches every name as a prefix.
    local needle = q:lower()
    local prefix, word, anywhere = {}, {}, {}
    for _, name in ipairs(names) do
      local hay = name:lower()
      local at = hay:find(needle, 1, true)
      if at == 1 then
        table.insert(prefix, name)
      elseif at and (" " .. hay):find(" " .. needle, 1, true) then
        table.insert(word, name)
      elseif at then
        table.insert(anywhere, name)
      end
    end
    local rows = {}
    for _, tier in ipairs({ prefix, word, anywhere }) do
      for _, name in ipairs(tier) do
        if q ~= "" and #rows == 8 then
          return rows
        end
        rows[#rows + 1] = row(name)
      end
    end
    return rows
  end,
}
