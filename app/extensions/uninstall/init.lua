-- Uninstall an app: `uninstall <text>` lists matching apps with the files they left in the Library.
-- Enter asks first, then moves the leftovers and the app to the Trash.
local home = os.getenv("HOME")

-- Leftovers are looked for only one level deep in these Library folders.
local FOLDERS = {
  "Application Support", "Caches", "Preferences", "Logs", "Saved Application State", "HTTPStorages",
  "WebKit", "Containers", "Group Containers", "Application Scripts", "Cookies",
}
-- The display name claims a folder only in these, and never one named like a standard Library folder.
local NAME_FOLDERS = { ["Application Support"] = true, Caches = true, Logs = true }
local STANDARD = {}
for _, name in ipairs(FOLDERS) do
  STANDARD[name:lower()] = true
end
for _, name in ipairs({
  "Library", "Fonts", "Frameworks", "Keychains", "Mail", "Messages", "Safari", "LaunchAgents", "Developer",
  "Calendars", "Mobile Documents", "Sounds", "Spelling", "Services", "Shortcuts", "Metadata", "Daemon Containers",
}) do
  STANDARD[name:lower()] = true
end
local TEAM = "^" .. string.rep("[%u%d]", 10) .. "%."

local function expand(path)
  return (path:gsub("^~/", home .. "/"))
end

-- Bundle identifiers by app path, read once: every search needs them for every installed app.
local ids = {}

local function installed(config)
  local dirs = { "/Applications", home .. "/Applications" }
  for _, dir in ipairs(config.app_dirs or {}) do
    dirs[#dirs + 1] = expand(dir)
  end
  local apps = {}
  for _, dir in ipairs(dirs) do
    for _, entry in ipairs(onesearch.fs.list(dir)) do
      local name = entry:match("^(.+)%.app$")
      if name then
        local path = dir .. "/" .. entry
        if ids[path] == nil then
          local plist = path .. "/Contents/Info.plist"
          local out, status = onesearch.exec("/usr/bin/plutil", { "-extract", "CFBundleIdentifier", "raw", "-o", "-", plist })
          ids[path] = status == 0 and out:gsub("%s+$", "") or false
        end
        if ids[path] then
          apps[#apps + 1] = { name = name, path = path, id = ids[path] }
        end
      end
    end
  end
  return apps
end

-- `entry` is `id` itself or a name inside its namespace: `id.` or `id-` followed by more.
local function within(id, entry)
  local after = entry:sub(#id + 1, #id + 1)
  return entry:sub(1, #id) == id and (after == "" or after == "." or after == "-")
end

local function claims(app, apps, folder, entry)
  local key = entry
  if folder == "Group Containers" then
    key = key:gsub(TEAM, ""):gsub("^group%.", "")
  end
  if within(app.id, key) then
    -- A longer installed identifier is more specific: dev.zed.Zed-Preview belongs to Zed Preview, not Zed.
    for _, other in ipairs(apps) do
      if #other.id > #app.id and within(other.id, key) then
        return false
      end
    end
    return true
  end
  local name = app.name:lower()
  if not NAME_FOLDERS[folder] or utf8.len(name) < 3 or STANDARD[name] or entry:lower() ~= name then
    return false
  end
  -- A name another installed app also has belongs to neither.
  for _, other in ipairs(apps) do
    if other.id ~= app.id and other.name:lower() == name then
      return false
    end
  end
  return true
end

local function size(kilobytes)
  local bytes = kilobytes * 1024
  if bytes >= 1e9 then
    return string.format("%.1f GB", bytes / 1e9)
  elseif bytes >= 1e6 then
    return string.format("%.1f MB", bytes / 1e6)
  end
  return string.format("%d KB", math.ceil(bytes / 1000))
end

local function row(app, apps, library)
  local found = {}
  for _, folder in ipairs(FOLDERS) do
    for _, entry in ipairs(onesearch.fs.list(library .. "/" .. folder)) do
      if claims(app, apps, folder, entry) then
        found[#found + 1] = library .. "/" .. folder .. "/" .. entry
      end
    end
  end
  local kilobytes = 0
  if #found > 0 then
    for count in onesearch.exec("/usr/bin/du", { "-sk", table.unpack(found) }):gmatch("(%d+)\t[^\n]*") do
      kilobytes = kilobytes + tonumber(count)
    end
  end
  local items = string.format("%d leftover item%s", #found, #found == 1 and "" or "s")
  return {
    title = "Uninstall " .. app.name,
    subtitle = items .. ", " .. size(kilobytes),
    run = function()
      local paths = table.concat(found, "\n")
      if not onesearch.confirm(string.format("Move %s and %s to the Trash?\n\n%s\n%s", app.name, items, paths, app.path)) then
        return
      end
      local function running()
        return onesearch.exec("/usr/bin/lsappinfo", { "find", "bundleid=" .. app.id }):find("ASN:") ~= nil
      end
      if running() then
        onesearch.exec("/usr/bin/osascript",
          { "-e", "on run argv", "-e", "tell application id (item 1 of argv) to quit", "-e", "end run", app.id })
        for _ = 1, 50 do
          if not running() then
            break
          end
          onesearch.sleep(100)
        end
        if running() then
          error(app.name .. " did not quit")
        end
      end
      -- The app goes last, so after a failure the uninstaller still finds it and can run again.
      for _, paths in ipairs({ found, { app.path } }) do
        if #paths > 0 then
          local _, status, err = onesearch.exec("/usr/bin/trash", paths)
          if status ~= 0 then
            error("trash failed: " .. err)
          end
        end
      end
    end,
  }
end

-- The search hook gets the text without the keyword, so the query hook notes whether it was typed.
local keyword = false

return {
  keyword = "uninstall",
  query = function(q)
    keyword = q:match("^uninstall ") ~= nil
    return q
  end,
  search = function(q)
    if not keyword or q == "" then
      return {}
    end
    local text = onesearch.fs.read(onesearch.dir .. "/config.json")
    local ok, config = pcall(onesearch.json.decode, text or "{}")
    config = ok and type(config) == "table" and config or {}
    local library = config.library_dir and expand(config.library_dir) or home .. "/Library"
    local apps = installed(config)
    -- The best 8; equal scores keep the apps' order.
    local found = {}
    for i, app in ipairs(apps) do
      local score = onesearch.match(q, app.name)
      if score then
        found[#found + 1] = { app = app, score = score, order = i }
      end
    end
    table.sort(found, function(a, b) return a.score > b.score or a.score == b.score and a.order < b.order end)
    local rows = {}
    for _, match in ipairs(found) do
      if #rows == 8 then
        break
      end
      -- Apps that live under /System, such as Safari through its link in /Applications, are never listed.
      if not onesearch.exec("/bin/realpath", { match.app.path }):find("^/System/") then
        rows[#rows + 1] = row(match.app, apps, library)
        rows[#rows].score = match.score
      end
    end
    return rows
  end,
}
