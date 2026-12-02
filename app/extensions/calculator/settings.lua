-- Settings from <onesearch.dir>/config.json, the file 1search itself reads, and the number format
-- they choose.

local settings = {}

-- The config file as a table; empty when it is missing or does not parse.
function settings.config()
  local ok, config = pcall(onesearch.json.decode, onesearch.fs.read(onesearch.dir .. "/config.json") or "")
  return ok and type(config) == "table" and config or {}
end

-- Writes a number such as `-12345.5` with the configured decimal mark, and groups numbers of
-- 10,000 and above: `-12,345.5`, or `-12.345,5` with `"number_format": "1.234,56"`.
function settings.format_number(text)
  local sign, whole, fraction = text:match("^(%-?)(%d+)%.?(%d*)$")
  if not sign then return text end
  local group, mark = ",", "."
  if settings.config().number_format == "1.234,56" then group, mark = ".", "," end
  if #whole >= 5 then whole = whole:reverse():gsub("%d%d%d", "%0" .. group):reverse():gsub("^%" .. group, "") end
  return sign .. whole .. (fraction ~= "" and mark .. fraction or "")
end

return settings
