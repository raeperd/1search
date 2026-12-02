-- Snippets: text and Markdown files in <onesearch.dir>/snippets/. Enter pastes the body with its
-- placeholders filled in. The folder is read on every search, so edits apply at once.

local keyword = "snip"
local by_keyword = false

-- Reads every snippet as { name, body }. A leading `---` block is front matter; its `name:` wins.
-- `{snippet:<name>}` becomes that snippet's body, one level deep.
local function read_snippets()
  local dir = onesearch.dir .. "/snippets"
  local snippets, bodies = {}, {}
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
      bodies[name:lower()] = body
    end
  end
  for _, snippet in ipairs(snippets) do
    snippet.body = snippet.body:gsub("{snippet:(.-)}", function(name) return bodies[name:lower()] end)
  end
  table.sort(snippets, function(a, b) return a.name:lower() < b.name:lower() end)
  return snippets
end

-- Puts `values` into the `{argument}` and `{argument name="..."}` placeholders in order; repeats of
-- one name share a value. Returns the text and the names of the arguments left without a value.
local function fill_arguments(body, values)
  local count, named, missing = 0, {}, {}
  local text = body:gsub("%b{}", function(token)
    local name = token == "{argument}" and "argument" or token:match('^{argument%s+name="(.*)"}$')
    if not name then return end
    if token ~= "{argument}" and named[name] then return named[name] end
    count = count + 1
    if not values[count] then missing[#missing + 1] = name end
    named[name] = values[count] or ""
    return named[name]
  end)
  return text, missing
end

local function fill(body)
  local clipboard = onesearch.clipboard.read() or ""
  return (body:gsub("%b{}", function(token)
    if token == "{date}" then return os.date("%Y-%m-%d") end
    if token == "{time}" then return os.date("%H:%M") end
    if token == "{clipboard}" then return clipboard end
    if token == "{cursor}" then return "" end
    local format = token:match('^{date%s+format="(.*)"}$')
    if format then return os.date(format) end
  end))
end

-- `typed` is the text after the snippet's name: one word per argument, the last taking the rest.
local function row(snippet, typed, score, order)
  local _, arguments = fill_arguments(snippet.body, {})
  local values = {}
  for word in typed:gmatch("%S+") do
    if #values < #arguments then
      values[#values + 1] = word
    else
      values[#values] = values[#values] .. " " .. word
    end
  end
  local body, missing = fill_arguments(snippet.body, values)
  return {
    title = missing[1] and snippet.name .. " " .. missing[1] .. "…" or snippet.name,
    score = score,
    order = order,
    subtitle = body:match("[^\r\n]*%S[^\r\n]*") or "",
    run = function() onesearch.paste(fill(body)) end,
    actions = { { title = "Copy to Clipboard", run = function() onesearch.clipboard.write(fill(body)) end } },
  }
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
    local results = {}
    for i, snippet in ipairs(read_snippets()) do
      -- The name, a space and more text fills the snippet's arguments.
      local prefix = snippet.name:lower() .. " "
      if text:sub(1, #prefix) == prefix and #select(2, fill_arguments(snippet.body, {})) > 0 then
        results[#results + 1] = row(snippet, q:sub(#prefix + 1), 100, i)
      else
        -- With the keyword, text in the body also finds a snippet, below every name match.
        local score = onesearch.match(text, snippet.name)
          or by_keyword and snippet.body:lower():find(text, 1, true) and 30
        if score then results[#results + 1] = row(snippet, "", score, i) end
      end
    end
    table.sort(results, function(a, b) return a.score > b.score or a.score == b.score and a.order < b.order end)
    if by_keyword then return results end
    return { table.unpack(results, 1, math.min(#results, 6)) }
  end,
}
