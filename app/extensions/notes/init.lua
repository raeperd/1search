-- Notes: Markdown files in <onesearch.dir>/notes, opened in 1search's notes window. The host
-- says which files are notes and which file a name is: onesearch.notes.list and .path.
local path = onesearch.notes.path

-- Every note, newest first.
local function notes()
  local found = {}
  for _, name in ipairs(onesearch.notes.list()) do
    local body = onesearch.fs.read(path(name)) or ""
    found[#found + 1] = { name = name, body = body, first = body:match("([^\n]*%S[^\n]*)") or "" }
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

return {
  keyword = "note",
  search = function(q, ctx)
    if not ctx.keyword then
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
    -- The file the text names, which is not always <text>.md; nil when it names none.
    local needle, rows, file = q:lower(), {}, path(q)
    for _, note in ipairs(notes()) do
      if note.name:lower():find(needle, 1, true) or note.body:lower():find(needle, 1, true) then
        rows[#rows + 1] = row(note)
      end
      -- Creating a note that already exists would overwrite it; macOS file names ignore case.
      if file and path(note.name):lower() == file:lower() then
        file = nil
      end
    end
    if file then
      rows[#rows + 1] = {
        title = 'Create note "' .. q .. '"',
        subtitle = "Note",
        run = function()
          onesearch.fs.write(file, "# " .. q .. "\n")
          onesearch.notes.open(q)
        end,
      }
    end
    return rows
  end,
}
