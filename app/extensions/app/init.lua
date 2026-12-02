-- 1search's own commands: its config file and folders, backups, updates, quitting.
local repo = "https://github.com/raeperd/1search"
local dir = onesearch.dir
-- Only Open Config File needs the file itself: where the app looks for it, as `config::path()` has it.
local config_file = os.getenv("NATIVECAST_CONFIG_FILE") or dir .. "/config.json"

-- `backup_dir` in the config, so a test can keep backups off the real Desktop.
local function backup_dir()
  return onesearch.config.backup_dir or os.getenv("HOME") .. "/Desktop"
end

local commands = {
  { title = "Open Config File", run = function()
    if not onesearch.fs.read(config_file) then
      local file = assert(io.open(config_file, "w"))
      file:write("{}\n")
      file:close()
    end
    onesearch.exec("/usr/bin/open", { "-t", config_file })
  end },
  { title = "Open Extensions Folder", run = function() onesearch.open(dir .. "/extensions") end },
  { title = "Open Data Folder", run = function() onesearch.open(dir) end },
  { title = "Export Backup", run = function()
    local out = backup_dir() .. "/1search-backup-" .. os.date("%Y-%m-%d-%H%M") .. ".zip"
    -- Clipboard history is history, not setup: its file and its folder stay out. -y keeps symbolic
    -- links as links.
    local args = { "-c", 'cd "$1" && shift && exec /usr/bin/zip -qry "$@"', "sh", dir, out, ".", "-x" }
    for _, name in ipairs(onesearch.clipboard.files()) do
      args[#args + 1] = name
      args[#args + 1] = name .. "/*"
    end
    local _, status, err = onesearch.exec("/bin/sh", args)
    assert(status == 0, err)
    -- Under the test harness Finder stays closed.
    if not os.getenv("NATIVECAST_CONTROL") then
      onesearch.exec("/usr/bin/open", { "-R", out })
    end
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
  { title = "1search Settings", run = function() onesearch.open("onesearch://settings") end },
  { title = "About 1search", run = function() onesearch.open(repo) end },
  { title = "Quit 1search", run = function() onesearch.open("onesearch://quit") end },
}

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
        rows[#rows + 1] = { title = command.title, subtitle = "1search", run = command.run, score = score }
      end
    end
    return rows
  end,
}
