-- Custom commands: named shell commands kept in <onesearch.dir>/commands.json, found by name.
-- Run Shell Command: `> <text>` runs the typed text.
-- Import Raycast Scripts: adds Raycast script commands to commands.json (raycast.lua).

-- Runs `cmd.command` in zsh from `cmd.dir` with `args` as $1, $2 …. With `cmd.output` it writes what
-- the command printed to <onesearch.dir>/output/<name>.txt and opens that; otherwise it copies stdout.
local function run(cmd, args)
  local home = os.getenv("HOME")
  local dir = (cmd.dir or home):gsub("^~", home)
  local started = os.time()
  local out, status, err = onesearch.exec("/usr/bin/env", {
    "ONESEARCH=1",
    "/bin/zsh",
    cmd.env and "-ilc" or "-lc",
    "cd -- '" .. dir:gsub("'", "'\\''") .. "' || exit\n" .. cmd.command,
    "zsh",
    table.unpack(args),
  })
  if cmd.output then
    local path = onesearch.dir .. "/output/" .. cmd.name .. ".txt"
    local line = table.concat({ cmd.command, table.unpack(args) }, " ")
    onesearch.fs.write(path, ("$ %s\nExit status %s, %d s\n\n%s%s"):format(line, tostring(status), os.time() - started, out, err))
    -- Under the test harness the editor stays closed: an open TextEdit would outlive the test.
    if not os.getenv("NATIVECAST_CONTROL") then
      onesearch.open(path)
    end
    return
  end
  if status ~= 0 then
    local last = err:gsub("%s+$", ""):match("([^\n]*)$")
    error(last ~= "" and last or ("exited with " .. tostring(status)), 0)
  end
  out = out:match("^%s*(.-)%s*$")
  if out ~= "" then
    onesearch.clipboard.write(out)
  end
end

-- `>` is a keyword, so `> echo hi` runs only this extension; the query hook notes whether it was typed.
local keyed = false

return {
  keyword = ">",
  query = function(q)
    keyed = q == ">" or q:sub(1, 2) == "> "
  end,
  search = function(q)
    local shell = keyed and q or q:match("^>%s*(.*)$")
    if shell then
      if shell == "" then
        return {}
      end
      return { { title = 'Run "' .. shell .. '"', subtitle = "Run Shell Command", run = function()
        run({ name = "Run Shell Command", command = shell, output = true }, {})
      end } }
    end

    local rows = {}
    local import = onesearch.match(q, "Import Raycast Scripts")
    if import then
      rows[1] = { title = "Import Raycast Scripts", subtitle = "Commands", score = import, run = require("raycast") }
    end
    local file = onesearch.fs.read(onesearch.dir .. "/commands.json") or "{}"
    for _, cmd in ipairs(onesearch.json.decode(file).commands or {}) do
      -- The whole name followed by arguments counts as an exact match.
      local score, rest = onesearch.match(q, cmd.name), ""
      if q:lower():sub(1, #cmd.name + 1) == cmd.name:lower() .. " " then
        score, rest = 100, q:sub(#cmd.name + 2)
      end
      if score then
        local args = {}
        for arg in rest:gmatch("%S+") do
          args[#args + 1] = arg
        end
        -- Names of arguments not typed yet go in the title; a name ending in `?` is optional.
        local title, missing = cmd.name, false
        for i, arg in ipairs(cmd.arguments or {}) do
          if i > #args then
            title = title .. " " .. arg:gsub("%?$", "") .. "…"
            missing = missing or arg:sub(-1) ~= "?"
          end
        end
        table.insert(rows, { title = title, subtitle = cmd.command, score = score, run = function()
          if missing then
            onesearch.search(cmd.name .. " ")
            return
          end
          if cmd.confirm ~= false and not onesearch.confirm("Run " .. cmd.name .. "?\n\n" .. cmd.command) then
            return
          end
          run(cmd, args)
        end })
      end
    end
    return rows
  end,
}
