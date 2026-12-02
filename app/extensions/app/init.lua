-- 1search's own commands: its config file and folders, backups, updates.
local repo = "https://github.com/raeperd/1search"
local dir = onesearch.dir
-- The app reads its settings from NATIVECAST_CONFIG_FILE when that is set.
local config_file = os.getenv("NATIVECAST_CONFIG_FILE") or dir .. "/config.json"

-- `backup_dir` in config.json, so a test can keep backups off the real Desktop.
local function backup_dir()
  local ok, config = pcall(onesearch.json.decode, onesearch.fs.read(config_file) or "")
  return ok and type(config) == "table" and config.backup_dir or os.getenv("HOME") .. "/Desktop"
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
    -- Clipboard history is history, not setup. -y keeps symbolic links as links.
    local _, status, err = onesearch.exec("/bin/sh", {
      "-c", 'cd "$1" && exec /usr/bin/zip -qry "$2" . -x clipboard.json', "sh", dir, out,
    })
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
  { title = "About 1search", run = function() onesearch.open(repo) end },
}

return {
  search = function(q)
    -- Counts characters, not the bytes of a multi-byte one.
    if select(2, q:gsub("[^\128-\191]", "")) < 2 then
      return {}
    end
    -- Name prefix, then word prefix. Case is ignored.
    local needle = q:lower()
    local prefix, word = {}, {}
    for _, command in ipairs(commands) do
      local hay = command.title:lower()
      if hay:find(needle, 1, true) == 1 then
        prefix[#prefix + 1] = command
      elseif (" " .. hay):find(" " .. needle, 1, true) then
        word[#word + 1] = command
      end
    end
    local rows = {}
    for _, tier in ipairs({ prefix, word }) do
      for _, command in ipairs(tier) do
        rows[#rows + 1] = { title = command.title, subtitle = "1search", run = command.run }
      end
    end
    return rows
  end,
}
