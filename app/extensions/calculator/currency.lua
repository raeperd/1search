-- Currency conversion. Rates come from a key-less JSON endpoint and are kept in the store with
-- the time they were fetched, so a search only goes to the network when they are six hours old.

local symbols = { ["$"] = "usd", ["€"] = "eur", ["£"] = "gbp", ["¥"] = "jpy", ["₩"] = "krw" }

local function rates_url()
  local ok, config = pcall(onesearch.json.decode, onesearch.fs.read(onesearch.dir .. "/config.json") or "")
  if ok and type(config) == "table" and type(config.rates_url) == "string" then return config.rates_url end
  return "https://open.er-api.com/v6/latest/USD"
end

-- The stored rates, fetched again when older than six hours; the old ones when that fails.
-- A failed fetch waits five minutes before the next try, so typing offline stays quick.
local function load_rates(saved)
  if saved and os.time() - saved.fetched < 6 * 3600 then return saved end
  if os.time() - (onesearch.store.get("rates_tried") or 0) < 300 then return saved end
  onesearch.store.set("rates_tried", os.time())
  local ok, fresh = pcall(function()
    local body, status = onesearch.http.get(rates_url())
    if status ~= 200 then error("status " .. status) end
    return { fetched = os.time(), rates = onesearch.json.decode(body).rates }
  end)
  if ok and type(fresh.rates) == "table" then
    onesearch.store.set("rates", fresh)
    return fresh
  end
  return saved
end

local function age(seconds)
  if seconds < 3600 then return "under an hour" end
  if seconds < 2 * 86400 then return math.floor(seconds / 3600) .. " h" end
  return math.floor(seconds / 86400) .. " days"
end

-- `100 usd to krw` or `$100 in krw`. `evaluate_amount(text)` returns the amount's value and its tidied
-- text, or nil. Returns the answer and the subtitle, or nil.
return function(text, evaluate_amount)
  for symbol, code in pairs(symbols) do
    local value, tail = text:match("^%s*" .. symbol:gsub("%$", "%%$") .. "(.-)(%s+%a+%s+%a+%s*)$")
    if value then text = value .. " " .. code .. tail end
  end
  local expression, from, word, to = text:match("^(.-)%s*%f[%a](%a%a%a)%s+(%a+)%s+(%a%a%a)%s*$")
  if not expression or (word:lower() ~= "to" and word:lower() ~= "in") then return nil end
  local value, tidied = evaluate_amount(expression)
  if not value then return nil end
  from, to = from:upper(), to:upper()
  local saved = onesearch.store.get("rates")
  -- Codes the stored rates lack are not currencies, so they are not worth a fetch.
  if saved and not (saved.rates[from] and saved.rates[to]) then return nil end
  saved = load_rates(saved)
  local rates = saved and saved.rates
  if not (rates and rates[from] and rates[to]) then return nil end
  local answer = string.format("%.2f %s", value / rates[from] * rates[to], to)
  return answer, tidied .. " " .. from .. " to " .. to .. " · rates " .. age(os.time() - saved.fetched) .. " old"
end
