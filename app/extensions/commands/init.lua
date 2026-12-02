-- Custom commands: named shell commands kept in <onesearch.dir>/commands.json, found by name.
-- Run Shell Command: `> <text>` runs the typed text.

local function quote(text)
  return "'" .. text:gsub("'", "'\\''") .. "'"
end

-- Runs `command` in zsh from `dir` with `args` as $1, $2 …, and copies what it prints.
local function run(command, dir, args)
  local home = os.getenv("HOME")
  dir = (dir or home):gsub("^~", home)
  local out, status, err = onesearch.exec(
    "/bin/zsh",
    { "-lc", "cd -- " .. quote(dir) .. " || exit\n" .. command, "zsh", table.unpack(args) }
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

-- 1 when the query starts with the name (the rest is arguments) or the name starts with the
-- query, 2 when a word of the name starts with the query.
local function match(name, q)
  local lname, lq = name:lower(), q:lower()
  if lq:sub(1, #lname) == lname and (#lq == #lname or lq:sub(#lname + 1, #lname + 1) == " ") then
    return 1, q:sub(#lname + 2)
  end
  if lname:sub(1, #lq) == lq then
    return 1, ""
  end
  for word in lname:gmatch("%S+") do
    if word:sub(1, #lq) == lq then
      return 2, ""
    end
  end
end

return {
  search = function(q)
    local shell = q:match("^>%s*(.*)$")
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
    local rows, later = {}, {}
    for _, cmd in ipairs(onesearch.json.decode(file).commands or {}) do
      local rank, rest = match(cmd.name, q)
      if rank then
        local args = {}
        for arg in rest:gmatch("%S+") do
          args[#args + 1] = arg
        end
        table.insert(rank == 1 and rows or later, { title = cmd.name, subtitle = cmd.command, run = function()
          if cmd.confirm ~= false and not onesearch.confirm("Run " .. cmd.name .. "?\n\n" .. cmd.command) then
            return
          end
          run(cmd.command, cmd.dir, args)
        end })
      end
    end
    table.move(later, 1, #later, #rows + 1, rows)
    return rows
  end,
}
