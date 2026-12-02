# Calculator

Type a calculation and the answer shows as a row: the title is the result and the subtitle is the
expression, tidied up. Enter copies the result. There is no keyword. Text that is not a
calculation, such as `calendar` or `1password`, shows no calculator row, and neither does a lone
number or constant like `42` or `pi`.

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

## Results

Results have at most 10 significant digits and no trailing zeros: `1/3` is `0.3333333333`,
`0.1+0.2` is `0.3`. Division by zero shows nothing.
