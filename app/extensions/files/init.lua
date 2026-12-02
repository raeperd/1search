-- File search: names in the home folder that contain the typed text, found by Spotlight.
local home = os.getenv("HOME")
local home_pattern = "^" .. home:gsub("%p", "%%%0")

local function find(text, limit, ctx)
  local out, status = onesearch.exec("mdfind", { "-name", text, "-onlyin", home })
  -- Text Spotlight cannot parse, such as `> echo hi`, fails with a message instead of paths.
  if ctx.cancelled() or status ~= 0 then
    return {}
  end
  local found = {}
  -- Spotlight can print thousands of paths; only the first 200 kept ones are parsed and ranked.
  for path in out:gmatch("[^\n]+") do
    if not (path .. "/"):find(home_pattern .. "/Library/") and not path:find("%.app/") then
      local folder, name = path:match("^(.*)/([^/]+)$")
      found[#found + 1] = { path = path, folder = folder, name = name, score = onesearch.match(text, name) or 0 }
      if #found >= 200 then
        break
      end
    end
  end
  table.sort(found, function(a, b)
    if a.score ~= b.score then
      return a.score > b.score
    end
    if #a.path ~= #b.path then
      return #a.path < #b.path
    end
    return a.path < b.path
  end)
  local results = {}
  for i = 1, math.min(limit, #found) do
    local file = found[i]
    results[i] = {
      title = file.name,
      subtitle = (file.folder:gsub(home_pattern, "~", 1)),
      run = function()
        onesearch.open(file.path)
      end,
    }
  end
  return results
end

-- The search hook gets the text without the keyword, so the query hook notes whether it was typed.
local keyword = false

return {
  keyword = "file",
  query = function(q)
    keyword = q:match("^file ") ~= nil
    return q
  end,
  search = function(q, ctx)
    if keyword then
      return q == "" and {} or find(q, 20, ctx)
    end
    -- In an ordinary search, files show only when the config turns them on, and then sit under
    -- named entries: a few, and only once the text says enough.
    if utf8.len(q) < 3 then
      return {}
    end
    local ok, config = pcall(onesearch.json.decode, onesearch.fs.read(onesearch.dir .. "/config.json") or "{}")
    if not (ok and type(config) == "table" and config.files_in_launcher == true) then
      return {}
    end
    local rows = find(q, 5, ctx)
    for _, row in ipairs(rows) do
      row.score = 30
    end
    return rows
  end,
}
