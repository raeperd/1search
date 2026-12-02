-- Fallbacks: below every ordinary search, rows that hand the typed text to another extension.
-- The config's `fallbacks` list picks which show and in what order. A fallback shows only while the
-- extension it hands over to is loaded, so turning that one off with `disabled` hides it.
local config_file = os.getenv("NATIVECAST_CONFIG_FILE") or onesearch.dir .. "/config.json"

-- Each fallback: the extension it hands over to, its title, and the search it runs.
local fallbacks = {
  ["Search Files"] = { "files", 'Search Files for "%s"', "file %s" },
  ["Define Word"] = { "dictionary", 'Define "%s"', "define %s" },
  ["Run Shell Command"] = { "commands", 'Run "%s" in Shell', "> %s" },
}

return {
  fallback = true,
  search = function(q)
    -- `> text` is already a shell command.
    if q:match("^>") then
      return {}
    end
    local ok, config = pcall(onesearch.json.decode, onesearch.fs.read(config_file) or "")
    config = ok and type(config) == "table" and config or {}
    local loaded = {}
    for _, name in ipairs(onesearch.extensions()) do
      loaded[name] = true
    end
    local rows = {}
    for _, name in ipairs(config.fallbacks or { "Search Files", "Define Word", "Run Shell Command" }) do
      local fallback = fallbacks[name]
      -- A definition is for a single word.
      if fallback and loaded[fallback[1]] and (name ~= "Define Word" or not q:find("%s")) then
        local search = fallback[3]:format(q)
        rows[#rows + 1] = {
          title = fallback[2]:format(q),
          subtitle = "Use with " .. name,
          -- Above a quicklink's search row (0), below every quicklink found by name.
          score = 1,
          run = function() onesearch.search(search) end,
        }
      end
    end
    return rows
  end,
}
