-- Fallbacks: below every ordinary search, rows that hand the typed text to another extension.
-- The config's `fallbacks` list picks which show and in what order. A fallback shows only while the
-- extension it hands over to is loaded, so turning that one off with `disabled` hides it.

-- Each fallback: the extension it hands over to, its title, and the search it runs.
local fallbacks = {
  ["Search Files"] = { "files", 'Search Files for "%s"', "file %s" },
}

return {
  fallback = true,
  search = function(q)
    local loaded = {}
    for _, name in ipairs(onesearch.extensions()) do
      loaded[name] = true
    end
    local rows = {}
    for _, name in ipairs(onesearch.config.fallbacks or { "Search Files" }) do
      local fallback = fallbacks[name]
      if fallback and loaded[fallback[1]] then
        local search = fallback[3]:format(q)
        rows[#rows + 1] = {
          title = fallback[2]:format(q),
          subtitle = "Use with " .. name,
          score = 1,
          run = function() onesearch.search(search) end,
        }
      end
    end
    return rows
  end,
}
