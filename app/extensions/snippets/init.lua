-- Snippets: text and Markdown files in <onesearch.dir>/snippets/. Enter pastes the body with its
-- placeholders filled in. `onesearch.snippets()` reads the folder on every search, so edits apply at once.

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
local function row(snippet, typed, score)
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
    subtitle = body:match("[^\r\n]*%S[^\r\n]*") or "",
    run = function() onesearch.paste(fill(body)) end,
    actions = { { title = "Copy to Clipboard", run = function() onesearch.clipboard.write(fill(body)) end } },
  }
end

return {
  keyword = "snip",
  search = function(q, ctx)
    local text = q:lower()
    if not ctx.keyword and utf8.len(text) < 2 then return {} end
    local results = {}
    for _, snippet in ipairs(onesearch.snippets()) do
      -- The name, a space and more text fills the snippet's arguments.
      local prefix = snippet.name:lower() .. " "
      if text:sub(1, #prefix) == prefix and #select(2, fill_arguments(snippet.body, {})) > 0 then
        results[#results + 1] = row(snippet, q:sub(#prefix + 1), 100)
      else
        -- With the keyword, text in the body also finds a snippet, below every name match.
        local score = onesearch.match(text, snippet.name)
          or ctx.keyword and snippet.body:lower():find(text, 1, true) and 30
        if score then results[#results + 1] = row(snippet, "", score) end
      end
    end
    if ctx.keyword then return results end
    return onesearch.best(results, 6)
  end,
}
