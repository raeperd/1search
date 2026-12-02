# Window management

Type part of a command's name and Enter moves and resizes the focused window of the app you were
working in, on the display that window is on. The launcher does not take focus, so that app stays
frontmost while you type. Rows are subtitled `Window`.

The extension ships in `app/extensions/windows`. All commands live in one table there: a name,
extra search words, and a function from the display's usable area (without menu bar and Dock) and
the window's current frame to the new frame. Custom sizes from the config join them; see
[Settings](#settings).

## Finding a command

Two or more characters are scored with `onesearch.match` against the name and the command's
search words, as applications are ([ranking.md](ranking.md)): the whole name, then the start of
the name, then the start of a word in it, then a search word or phrase, then the initials of its
words, then the text anywhere in the name. The best 6 are listed; equal scores
keep the table's order. `half` lists the four halves and Center Half; `right` lists Right Half
first.

## Commands

| Group    | Commands |
| -------- | -------- |
| Halves   | Left Half, Right Half, Top Half, Bottom Half |
| Quarters | Top Left Quarter, Top Right Quarter, Bottom Left Quarter, Bottom Right Quarter |
| Fourths  | First Three Fourths, Last Three Fourths |
| Thirds   | First Third, Center Third, Last Third, First Two Thirds, Last Two Thirds |
| Sizing   | Maximize, Almost Maximize, Maximize Height, Maximize Width, Reasonable Size, Center, Center Half, Center Two Thirds, Make Larger, Make Smaller |
| Moving   | Move Left, Move Right, Move Up, Move Down, Move to Left Edge, Move to Right Edge, Move to Top Edge, Move to Bottom Edge |
| Displays | Move to Next Display, Move to Previous Display |
| Full screen | Toggle Fullscreen |
| Undo     | Restore Window |

## Sizes

- Edges are rounded to whole points, so neighbouring thirds meet without a gap or an overlap.
- Almost Maximize is 90% of the screen, centred.
- Reasonable Size is 60% of the screen, centred, and never larger than 1025 × 900.
- Center keeps the window's size. Center Half is half the width at full height, centred, and
  Center Two Thirds two thirds of it.
- On a portrait display (taller than wide) the thirds, two thirds, three fourths, Center Half and
  Center Two Thirds stack top to bottom: First Third is the top row. Left, Right, Top and Bottom
  commands keep their side.
- Maximize Height and Maximize Width fill one direction and keep the other.
- Move Left, Right, Up and Down move the window by a tenth of the screen and stop at its edge. The
  Move to … Edge commands keep the size and put the window against that edge.
- Make Larger and Make Smaller change the size by 5% of the screen, about the window's centre, and
  stay between 200 × 150 and the full screen. The window is kept on the screen.
- Move to Next Display and Move to Previous Display keep the window's position and size relative
  to the usable area, on the next or previous display in the system's order, wrapping around.

## Toggle Fullscreen

The window API cannot enter fullscreen, so Toggle Fullscreen presses the app's own `Enter Full
Screen` or `Exit Full Screen` menu item, under whichever menu the app keeps it. An app without one
is left alone. It does not change the Restore point.

## Restore Window

Each command that moves the window saves the frame it had before, with the app's name, in the
extension's store. Restore Window puts the frontmost window back to that frame when it belongs to
the same app. Restore Window is a command too, so pressing it again undoes the restore.

## Settings

The extension reads these keys from the [config file](config.md) each time it uses one:

| Key              | Value                                      | Default  |
| ---------------- | ------------------------------------------ | -------- |
| `window_gap`     | Points around tiled windows                | `0`      |
| `window_cycling` | `"none"`, `"sizes"` or `"displays"`         | `"none"` |
| `window_sizes`   | A list of custom sizes                     | none     |

**Gap.** The halves, quarters, thirds, two thirds, three fourths, Maximize, Center Half and Center
Two Thirds keep `window_gap` points from the screen's border, and half of it on edges inside the
screen (rounded so the two halves still add up to the gap), so two windows side by side have one
gap between them.

**Cycling.** With `"sizes"`, running the same half twice in a row on a window already there (within
2 points) makes it one third, then two thirds, then half again, keeping its side. With
`"displays"`, it moves the window to the same half of the next display. Any other command in
between starts the cycle over. The halves are the only commands that cycle.

**Custom sizes.** Each entry of `window_sizes` becomes a command of its name:

```json
{ "window_sizes": [{ "name": "Reading", "width": "60%", "height": "900", "position": "center" }] }
```

`width` and `height` are points or a percentage of the screen, and never larger than the screen.
`position` is one of the nine cells `top-left`, `top`, `top-right`, `left`, `center`, `right`,
`bottom-left`, `bottom` and `bottom-right`. Custom sizes get no gap and do not cycle.
