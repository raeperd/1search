-- Apple Shortcuts: the shortcuts from the Shortcuts app, run with Enter.
local names, read_at = {}, nil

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
    -- Empty text matches every name as a prefix. Equal scores keep library order.
    local found = {}
    for i, name in ipairs(names) do
      local score = onesearch.match(q, name)
      if score then
        found[#found + 1] = { name = name, score = score, order = i }
      end
    end
    table.sort(found, function(a, b)
      return a.score > b.score or a.score == b.score and a.order < b.order
    end)
    local rows = {}
    for _, shortcut in ipairs(found) do
      if q ~= "" and #rows == 8 then
        break
      end
      rows[#rows + 1] = {
        title = shortcut.name,
        subtitle = "Shortcut",
        score = shortcut.score,
        run = function() onesearch.exec("/usr/bin/shortcuts", { "run", shortcut.name }) end,
      }
    end
    return rows
  end,
}
