-- Snippets: text and Markdown files in <onesearch.dir>/snippets/. Enter copies the body with its
-- placeholders filled in. The folder is read on every search, so edits apply at once.

local keyword = "snip"
local by_keyword = false

-- Reads every snippet as { name, body }. A leading `---` block is front matter; its `name:` wins.
local function read_snippets()
  local dir = onesearch.dir .. "/snippets"
  local snippets = {}
  for _, file in ipairs(onesearch.fs.list(dir)) do
    local stem = file:match("^(.+)%.txt$") or file:match("^(.+)%.md$")
    local text = stem and onesearch.fs.read(dir .. "/" .. file)
    if text then
      local name, body = stem, text
      local front, rest = text:match("^%-%-%-\r?\n(.-)\r?\n%-%-%-\r?\n?(.*)$")
      if front then
        body = rest
        for line in (front .. "\n"):gmatch("(.-)\r?\n") do
          local value = line:match("^name:%s*(.-)%s*$")
          if value and value ~= "" then name = value:match('^"(.*)"$') or value end
        end
      end
      snippets[#snippets + 1] = { name = name, body = body }
    end
  end
  table.sort(snippets, function(a, b) return a.name:lower() < b.name:lower() end)
  return snippets
end

local function fill(body)
  local clipboard = onesearch.clipboard.read() or ""
  return (body:gsub("%b{}", function(token)
    if token == "{date}" then return os.date("%Y-%m-%d") end
    if token == "{time}" then return os.date("%H:%M") end
    if token == "{clipboard}" then return clipboard end
    local format = token:match('^{date%s+format="(.*)"}$')
    if format then return os.date(format) end
  end))
end

local function row(snippet)
  return {
    title = snippet.name,
    subtitle = snippet.body:match("[^\r\n]*%S[^\r\n]*") or "",
    run = function() onesearch.clipboard.write(fill(snippet.body)) end,
  }
end

-- 1 for a name prefix, 2 for a prefix of a later word in the name, nil otherwise.
local function name_rank(name, text)
  name = name:lower()
  if name:sub(1, #text) == text then return 1 end
  for start in name:gmatch("[^%w]()%w") do
    if name:sub(start, start + #text - 1) == text then return 2 end
  end
end

return {
  keyword = keyword,
  -- Search gets the text without the keyword, so note here whether the keyword was typed.
  query = function(q)
    by_keyword = q == keyword or q:sub(1, #keyword + 1) == keyword .. " "
    return q
  end,
  search = function(q)
    local text = q:lower()
    if not by_keyword and utf8.len(text) < 2 then return {} end
    local tiers = { {}, {}, {} }
    for _, snippet in ipairs(read_snippets()) do
      local rank = text == "" and 1 or name_rank(snippet.name, text)
      if not rank and by_keyword and snippet.body:lower():find(text, 1, true) then rank = 3 end
      if rank then table.insert(tiers[rank], row(snippet)) end
    end
    local results = {}
    for _, tier in ipairs(tiers) do
      for _, result in ipairs(tier) do
        if not by_keyword and #results == 6 then return results end
        results[#results + 1] = result
      end
    end
    return results
  end,
}
