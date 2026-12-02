-- Notes: Markdown files in <onesearch.dir>/notes, opened in 1search's notes window.
local dir = onesearch.dir .. "/notes"

local function path(name)
  return dir .. "/" .. name .. ".md"
end

-- Every note, newest first: `ls -t` sorts by modification time, which fs.list does not report.
local function notes()
  local found = {}
  for file in onesearch.exec("/bin/ls", { "-t", dir }):gmatch("[^\n]+") do
    local name = file:match("^(.+)%.md$")
    if name then
      local body = onesearch.fs.read(path(name)) or ""
      found[#found + 1] = { name = name, body = body, first = body:match("([^\n]*%S[^\n]*)") or "" }
    end
  end
  return found
end

local function row(note)
  return {
    title = note.name,
    subtitle = note.first:match("^%s*(.-)%s*$"),
    run = function()
      onesearch.notes.open(note.name)
    end,
    actions = {
      {
        title = "Open in Default Editor",
        run = function()
          onesearch.open(path(note.name))
        end,
      },
    },
  }
end

-- The search hook gets the text without the keyword, so the query hook notes whether it was typed.
local keyword = false

return {
  keyword = "note",
  query = function(q)
    keyword = q == "note" or q:match("^note ") ~= nil
    return q
  end,
  search = function(q)
    if not keyword then
      -- In an ordinary search, the 3 notes whose names match best; equal scores keep newest first.
      if utf8.len(q) < 3 then
        return {}
      end
      local rows, all = {}, notes()
      for i, note in ipairs(all) do
        local score = onesearch.match(q, note.name)
        if score then
          rows[#rows + 1] = row(note)
          rows[#rows].score, rows[#rows].order = score, i
        end
      end
      table.sort(rows, function(a, b) return a.score > b.score or a.score == b.score and a.order < b.order end)
      rows = { table.unpack(rows, 1, math.min(#rows, 3)) }
      -- The window's own commands: the last note edited, and a new note named by its first line.
      for _, command in ipairs({
        { title = "Show Notes", name = all[1] and all[1].name or "" },
        { title = "Create Note", name = "" },
      }) do
        local score = onesearch.match(q, command.title)
        if score then
          rows[#rows + 1] = {
            title = command.title,
            subtitle = "Notes",
            score = score,
            run = function()
              onesearch.notes.open(command.name)
            end,
          }
        end
      end
      return rows
    end
    local line = q:match("^%+%s+(.+)$")
    if line then
      return {
        {
          title = "Add to today's note",
          subtitle = "- " .. line,
          run = function()
            onesearch.fs.append(path(os.date("%Y-%m-%d")), "- " .. line .. "\n")
          end,
        },
      }
    end
    local needle, rows, exists = q:lower(), {}, false
    for _, note in ipairs(notes()) do
      if note.name:lower():find(needle, 1, true) or note.body:lower():find(needle, 1, true) then
        rows[#rows + 1] = row(note)
      end
      exists = exists or note.name:lower() == needle
    end
    -- Creating a note that already exists would overwrite it; macOS file names ignore case.
    if q ~= "" and not exists then
      rows[#rows + 1] = {
        title = 'Create note "' .. q .. '"',
        subtitle = "Note",
        run = function()
          onesearch.fs.write(path(q), "# " .. q .. "\n")
          onesearch.notes.open(q)
        end,
      }
    end
    return rows
  end,
}
