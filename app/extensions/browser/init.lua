-- Open in Browser: when the typed text looks like a web address, offer to open it.
return {
  search = function(q)
    if q:find("%s") then
      return {}
    end
    local host, rest = q:match("^([%w.-]+)(.*)$")
    local url
    if q:match("^https?://.") then
      url = q
    elseif host and (rest == "" or rest:match("^[:/]")) then
      if host == "localhost" then
        url = "http://" .. q
      elseif host:match("^[%w-]+%.[%w.-]*%a$") then
        url = "https://" .. q
      end
    end
    if not url then
      return {}
    end
    -- A direct answer to the typed text ranks above every name match.
    return { { title = "Open in Browser", subtitle = url, url = url, score = 150 } }
  end,
}
