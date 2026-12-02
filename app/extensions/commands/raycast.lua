-- Import Raycast Scripts: adds a custom command for each Raycast script command in the folder named by
-- `raycast_scripts_dir` in <onesearch.dir>/config.json.

-- The custom command for the Raycast script at `path`, or nil when it has no shebang or no title.
local function from_script(dir, path)
  -- A folder in the list fails to read.
  local ok, text = pcall(onesearch.fs.read, path)
  if not ok or not text or text:sub(1, 2) ~= "#!" then
    return nil
  end
  text = text .. "\n"
  local field = function(name)
    return text:match("@raycast%." .. name .. "[ \t]+([^\n]-)%s*\n")
  end
  local title = field("title")
  if not title then
    return nil
  end
  local arguments = {}
  for i = 1, 3 do
    local argument = field("argument" .. i)
    if argument then
      local spec = onesearch.json.decode(argument)
      arguments[#arguments + 1] = (spec.placeholder or ("Argument " .. i)) .. (spec.optional == true and "?" or "")
    end
  end
  local mode = field("mode")
  return {
    name = title,
    command = "'" .. path:gsub("'", "'\\''") .. "' \"$@\"",
    dir = field("currentDirectoryPath") or dir,
    confirm = field("needsConfirmation") == "true",
    output = mode == "compact" or mode == "fullOutput",
    arguments = arguments,
  }
end

return function()
  local config = onesearch.json.decode(onesearch.fs.read(onesearch.dir .. "/config.json") or "{}")
  local dir = config.raycast_scripts_dir
  if type(dir) ~= "string" then
    error("Set raycast_scripts_dir in config.json to the scripts folder", 0)
  end
  dir = dir:gsub("^~", os.getenv("HOME"))
  local path = onesearch.dir .. "/commands.json"
  local file = onesearch.json.decode(onesearch.fs.read(path) or "{}")
  file.commands = file.commands or {}
  local taken, added = {}, {}
  for _, cmd in ipairs(file.commands) do
    taken[cmd.name] = true
  end
  for _, name in ipairs(onesearch.fs.list(dir)) do
    local cmd = from_script(dir, dir .. "/" .. name)
    if cmd and not taken[cmd.name] then
      taken[cmd.name] = true
      added[#added + 1] = cmd
    end
  end
  if #added == 0 then
    error("No new Raycast scripts in " .. dir, 0)
  end
  if not onesearch.confirm(("Add %d Raycast script commands to commands.json?"):format(#added)) then
    return
  end
  table.move(added, 1, #added, #file.commands + 1, file.commands)
  onesearch.fs.write(path, onesearch.json.encode(file) .. "\n")
end
