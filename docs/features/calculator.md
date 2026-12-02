# Calculator

Type a calculation and the answer shows as a row: the title is the result and the subtitle is the
expression, tidied up. Enter copies the result and adds it to the history. The keyword `calc` is
optional: `calc 2+2` shows only the calculator's row, and `calc` alone shows the history. Like any
keyword, it hides app results, so find the Calculator app by typing more of its name. Text that is
not a calculation, such as `calendar` or `1password`, shows no calculator row, and neither does a
lone number or constant like `42` or `pi`, except a 9- or 10-digit number, which is read as Unix
time.

The extension ships in `app/extensions/calculator`. It parses the text itself; nothing you type is
run as Lua.

## Arithmetic

`+ - * / ^`, parentheses and decimals: `2+2`, `(3 + 4) * 2`, `2^10`. `x` and `×` also multiply,
so `3x3` is 9. `%` between two numbers is the remainder (`10 % 3` is 1); anywhere else it means
percent.

Functions: `sqrt`, `abs`, `round`, `floor`, `ceil`, `min`, `max`, `sin`, `cos`, `tan` (radians),
`log` (base 10) and `ln`. Constants: `pi` and `e`. `max(1, 5, 3)` is 5.

## Percentages

| You type   | You get |
| ---------- | ------- |
| `12% of 80` | 9.6    |
| `80 + 10%`  | 88     |
| `80 - 10%`  | 72     |

## Units

Convert with `to` or `in`: `5 km to mi`, `72 f in c`, `1.5 gb to mb`. The amount before the unit
may be any expression, as in `2 * 3 kg to lb`.

| Kind        | Units                          |
| ----------- | ------------------------------ |
| Length      | mm, cm, m, km, in, ft, yd, mi  |
| Mass        | g, kg, oz, lb                  |
| Temperature | c, f, k                        |
| Data        | b, kb, mb, gb, tb (1 kb = 1000 b) |
| Time        | s, min, h, day                 |

## Currency

Convert money with `to` or `in` and three-letter currency codes: `100 usd to krw`,
`50 eur in usd`, `1500 jpy to usd`. A `$`, `€`, `£`, `¥` or `₩` in front of the amount names its
currency, as in `$100 to krw` or `₩14000 to usd`; the target still needs its code. Money answers have
two decimal places.

Rates come from `https://open.er-api.com/v6/latest/USD`, a free endpoint that needs no key. They
are kept with the time they were fetched in `<onesearch.dir>/data/calculator.json` and fetched again
once they are six hours old. When that fails, as with no network, the last stored rates are used
and the next try waits five minutes.
The subtitle says how old the rates are, as in `100 USD to KRW · rates 3 h old`.

To use another endpoint that answers in the same shape, `{"rates": {"USD": 1, "KRW": 1400, ...}}`,
set `rates_url` in `<onesearch.dir>/config.json`:

```json
{ "rates_url": "https://example.com/latest.json" }
```

## Dates

Dates use the Mac's time zone. A date can be `today`, `tomorrow`, `yesterday`, `2026-03-01`,
`25 dec`, `dec 25` or `25 december 2027`.

| You type                                   | You get                       |
| ------------------------------------------ | ----------------------------- |
| `today + 3 weeks`                          | Wednesday, 23 December 2026   |
| `2026-01-31 + 1 month - 2 days`            | Thursday, 26 February 2026    |
| `days until 25 dec`                        | 23 days                       |
| `days between 2026-01-01 and 2026-03-01`   | 59 days                       |
| `1767225600`                               | The date and time it stands for |
| `unix now`                                 | The current Unix time         |

Shifts are in days, weeks, months or years. Adding months keeps the day of the month, or takes
the month's last day when it is shorter. A date without a year in `days until` is the next one: after 25 December, `days until 25 dec`
counts to next year's.

## Time zones

`time in tokyo` shows the time there; `3pm seoul in new york` converts a time of today from one
place to another. A time can be `3pm`, `3:30 pm` or `15:00`.

About 70 cities are known, from Tokyo, Seoul and Sydney to London, New York and São Paulo
(typed `sao paulo`). For a city, the system's `date` command converts the time, so daylight-saving
time is applied. Zone abbreviations are fixed offsets that ignore daylight saving: `utc`, `gmt`,
`wet`, `cet`, `cest`, `eet`, `eest`, `msk`, `ist`, `sgt`, `hkt`, `kst`, `jst`, `aest`, `aedt`,
`nzst`, `nzdt`, `est`, `edt`, `cst` (US Central), `cdt`, `mst`, `mdt`, `pst` and `pdt`. So
`time in est` is UTC-5 even in summer.

## Results

Results have at most 10 significant digits and no trailing zeros: `1/3` is `0.3333333333`,
`0.1+0.2` is `0.3`. Division by zero shows nothing.

Results of 10,000 and above are grouped: `12345.5 + 1` is `12,346.5`. Set `number_format` in
`<onesearch.dir>/config.json` to `"1.234,56"` for a dot between groups and a decimal comma
(`12.346,5`); the default is `"1,234.56"`. Enter copies the result as shown. Typed numbers always
use a decimal point.

## History

Each result copied with Enter goes to the top of the history, which keeps the last 50 in
`<onesearch.dir>/data/calculator.json`. Type `calc` to list it, newest first; Enter on an entry
copies its result again.
