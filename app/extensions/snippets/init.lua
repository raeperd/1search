-- Snippets: text and Markdown files in <onesearch.dir>/snippets/. Enter pastes the body with its
-- placeholders filled in. `onesearch.snippets()` reads the folder on every search, so edits apply at once.

-- `typed` is the text after the snippet's name, which fills its arguments. The subtitle shows
-- them filled in; the other placeholders are filled in when the row runs.
local function row(snippet, typed, score)
  local preview, missing = onesearch.placeholders.fill(snippet.body, { arguments = typed, arguments_only = true })
  local title = snippet.name
  for _, name in ipairs(missing) do
    title = title .. " " .. name .. "…"
  end
  local function body() return (onesearch.placeholders.fill(snippet.body, { arguments = typed })) end
  return {
    title = title,
    score = score,
    subtitle = preview:match("[^\r\n]*%S[^\r\n]*") or "",
    run = function() onesearch.paste(body()) end,
    actions = { { title = "Copy to Clipboard", run = function() onesearch.clipboard.write(body()) end } },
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
      if text:sub(1, #prefix) == prefix and #onesearch.placeholders.arguments(snippet.body) > 0 then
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
