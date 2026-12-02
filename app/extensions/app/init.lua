-- 1search's own commands: its config file and folders, backups, updates.
local repo = "https://github.com/raeperd/1search"
local dir = onesearch.dir

-- `backup_dir` in config.json, so a test can keep backups off the real Desktop.
local function backup_dir()
  local ok, config = pcall(onesearch.json.decode, onesearch.fs.read(dir .. "/config.json") or "")
  return ok and type(config) == "table" and config.backup_dir or os.getenv("HOME") .. "/Desktop"
end

local function reveal(path)
  -- Under the test harness Finder stays closed.
  if not os.getenv("NATIVECAST_CONTROL") then
    onesearch.exec("/usr/bin/open", { "-R", path })
  end
end

local commands = {
  { "Open Config File", function()
    local path = dir .. "/config.json"
    if not onesearch.fs.read(path) then
      local file = assert(io.open(path, "w"))
      file:write("{}\n")
      file:close()
    end
    onesearch.exec("/usr/bin/open", { "-t", path })
  end },
  { "Open Extensions Folder", function() onesearch.open(dir .. "/extensions") end },
  { "Open Data Folder", function() onesearch.open(dir) end },
  { "Export Backup", function()
    local out = backup_dir() .. "/1search-backup-" .. os.date("%Y-%m-%d-%H%M") .. ".zip"
    -- Clipboard history is history, not setup. -y keeps symbolic links as links.
    local _, status, err = onesearch.exec("/bin/sh", {
      "-c", 'cd "$1" && exec /usr/bin/zip -qry "$2" . -x clipboard.json', "sh", dir, out,
    })
    assert(status == 0, err)
    reveal(out)
  end },
  { "Import Backup", function()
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
  { "Check for Updates", function()
    local body, status = onesearch.http.get("https://api.github.com/repos/raeperd/1search/releases/latest")
    local ok, release = pcall(onesearch.json.decode, body)
    onesearch.open(status == 200 and ok and release.html_url or repo .. "/releases")
  end },
  { "About 1search", function() onesearch.open(repo) end },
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
      local hay = command[1]:lower()
      if hay:find(needle, 1, true) == 1 then
        prefix[#prefix + 1] = command
      elseif (" " .. hay):find(" " .. needle, 1, true) then
        word[#word + 1] = command
      end
    end
    local rows = {}
    for _, tier in ipairs({ prefix, word }) do
      for _, command in ipairs(tier) do
        rows[#rows + 1] = { title = command[1], subtitle = "1search", run = command[2] }
      end
    end
    return rows
  end,
}
