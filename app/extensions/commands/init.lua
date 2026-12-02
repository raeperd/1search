-- Custom commands: named shell commands kept in <onesearch.dir>/commands.json, found by name.
-- Run Shell Command: `> <text>` runs the typed text.

-- Runs `command` in zsh from `dir` with `args` as $1, $2 …, and copies what it prints.
local function run(command, dir, args)
  local home = os.getenv("HOME")
  dir = (dir or home):gsub("^~", home)
  local out, status, err = onesearch.exec(
    "/bin/zsh",
    { "-lc", "cd -- '" .. dir:gsub("'", "'\\''") .. "' || exit\n" .. command, "zsh", table.unpack(args) }
  )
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
        run(shell, nil, {})
      end } }
    end

    local file = onesearch.fs.read(onesearch.dir .. "/commands.json")
    if not file then
      return {}
    end
    local rows = {}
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
        table.insert(rows, { title = cmd.name, subtitle = cmd.command, score = score, run = function()
          if cmd.confirm ~= false and not onesearch.confirm("Run " .. cmd.name .. "?\n\n" .. cmd.command) then
            return
          end
          run(cmd.command, cmd.dir, args)
        end })
      end
    end
    return rows
  end,
}
