-- Open in Browser: when the typed text looks like a web address, offer to open it.
return {
  search = function(q)
    if q:find("%s") then
      return {}
    end
    local url
    if q:match("^https?://.") then
      url = q
    elseif q == "localhost" or q:match("^localhost[:/]") then
      url = "http://" .. q
    elseif q:match("^[%w-]+%.[%w.-]*%a$") or q:match("^[%w-]+%.[%w.-]*%a[:/]") then
      url = "https://" .. q
    else
      return {}
    end
    return { { title = "Open in Browser", subtitle = url, url = url } }
  end,
}
