-- 1search's own commands: its settings, config file and folders, backups, updates, quitting.
local repo = "https://github.com/raeperd/1search"
local dir = onesearch.dir
-- Only opening the config file needs the file itself: where the app looks for it, as `config::path()` has it.
local config_file = dir .. "/config.json"

-- `open` itself, for the flags `onesearch.open` does not take: -t opens in the default text editor
-- and -R selects in a Finder window. A test names another program in NATIVECAST_OPEN.
local open = os.getenv("NATIVECAST_OPEN") or "/usr/bin/open"

local function open_config()
  local file = assert(io.open(config_file, "a"))
  if file:seek("end") == 0 then
    file:write("{}\n")
  end
  file:close()
  onesearch.exec(open, { "-t", config_file })
end

-- `backup_dir` in the config, so a test can keep backups off the real Desktop.
local function backup_dir()
  return onesearch.config.backup_dir or os.getenv("HOME") .. "/Desktop"
end

local commands = {
  { title = "Open Config File", run = open_config },
  { title = "Open Extensions Folder", run = function() onesearch.open(dir .. "/extensions") end },
  { title = "Open Data Folder", run = function() onesearch.open(dir) end },
  { title = "Export Backup", run = function()
    local out = backup_dir() .. "/1search-backup-" .. os.date("%Y-%m-%d-%H%M") .. ".zip"
    -- Clipboard history is history, not setup: its file and its folder stay out. -y keeps symbolic
    -- links as links.
    local args = { "-c", 'cd "$1" && shift && exec /usr/bin/zip -qry "$@"', "sh", dir, out, ".", "-x" }
    for _, name in ipairs({ "clipboard.json", "clipboard" }) do
      args[#args + 1] = name
      args[#args + 1] = name .. "/*"
    end
    local _, status, err = onesearch.exec("/bin/sh", args)
    assert(status == 0, err)
    onesearch.exec(open, { "-R", out })
  end },
  { title = "Import Backup", run = function()
    local folder, newest = backup_dir(), nil
    for _, name in ipairs(onesearch.fs.list(folder)) do
      if name:match("^1search%-backup%-.*%.zip$") and (not newest or name > newest) then
        newest = name
      end
    end
    assert(newest, "no 1search-backup-*.zip in " .. folder)
    if onesearch.confirm("Restore " .. newest .. " over " .. dir .. "?") then
      local _, status, err = onesearch.exec("/usr/bin/unzip", { "-oq", folder .. "/" .. newest, "-d", dir })
      assert(status == 0, err)
    end
  end },
  { title = "Check for Updates", run = function()
    -- Offline, or no release yet: the releases page.
    local ok, body, status = pcall(onesearch.http.get, "https://api.github.com/repos/raeperd/1search/releases/latest")
    local decoded, release = pcall(onesearch.json.decode, ok and status == 200 and body or "")
    onesearch.open(decoded and release.html_url or repo .. "/releases")
  end },
  -- ⌘, runs this row. The settings with no row of their own below are edited in the file.
  { title = "1search Settings", run = open_config },
  { title = "About 1search", run = function() onesearch.open(repo) end },
  { title = "Quit 1search", run = function() onesearch.open("onesearch://quit") end },
}

-- A row for each value of the settings with a few to pick from, such as `Theme: Light` and
-- `Drag to Move: On`: { title, config field, values }, the default first.
for _, setting in ipairs({
  { "Theme", "theme", { "dark", "light", "system" } },
  { "Interface Size", "size", { "default", "large", "larger" } },
  { "Window Mode", "window_mode", { "expanded", "compact" } },
  { "Drag to Move", "drag_to_move", { false, true } },
  { "Launch at Login", "launch_at_login", { false, true } },
}) do
  local title, field, values = table.unpack(setting)
  for _, value in ipairs(values) do
    local name = value == true and "On" or value == false and "Off" or value:gsub("^%l", string.upper)
    commands[#commands + 1] = {
      title = title .. ": " .. name,
      run = function() onesearch.config[field] = value end,
      current = function()
        local now = onesearch.config[field]
        if now == nil then
          now = values[1]
        end
        return now == value
      end,
    }
  end
end

return {
  search = function(q)
    -- Counts characters, not the bytes of a multi-byte one.
    if select(2, q:gsub("[^\128-\191]", "")) < 2 then
      return {}
    end
    local rows = {}
    for _, command in ipairs(commands) do
      local score = onesearch.match(q, command.title)
      if score then
        local subtitle = command.current and command.current() and "1search, current" or "1search"
        rows[#rows + 1] = { title = command.title, subtitle = subtitle, run = command.run, score = score }
      end
    end
    return rows
  end,
}
