# Window management

Type part of a command's name and Enter moves and resizes the focused window of the app you were
working in, on the display that window is on. The launcher does not take focus, so that app stays
frontmost while you type. Rows are subtitled `Window`.

The extension ships in `app/extensions/windows`. All commands live in one table there: a name,
extra search words, and a function from the display's usable area (without menu bar and Dock) and
the window's current frame to the new frame.

## Finding a command

Two or more characters list commands whose name starts with the text first, then those where it
starts at a word of the name or of the search words, in table order, at most 6. `half` lists the
four halves and Center Half; `max` lists Maximize and Almost Maximize; `two thirds` lists First Two
Thirds and Last Two Thirds.

## Commands

| Group    | Commands |
| -------- | -------- |
| Halves   | Left Half, Right Half, Top Half, Bottom Half |
| Quarters | Top Left Quarter, Top Right Quarter, Bottom Left Quarter, Bottom Right Quarter |
| Thirds   | First Third, Center Third, Last Third, First Two Thirds, Last Two Thirds |
| Sizing   | Maximize, Almost Maximize, Reasonable Size, Center, Center Half, Make Larger, Make Smaller |
| Displays | Move to Next Display, Move to Previous Display |
| Undo     | Restore Window |

## Sizes

- Edges are rounded to whole points, so neighbouring thirds meet without a gap or an overlap.
- Almost Maximize is 90% of the screen, centred.
- Reasonable Size is 60% of the screen, centred, and never larger than 1025 × 900.
- Center keeps the window's size. Center Half is half the width at full height, centred.
- Make Larger and Make Smaller change the size by 5% of the screen, about the window's centre, and
  stay between 200 × 150 and the full screen. The window is kept on the screen.
- Move to Next Display and Move to Previous Display keep the window's position and size relative
  to the usable area, on the next or previous display in the system's order, wrapping around.

## Restore Window

Each command that moves the window saves the frame it had before, with the app's name, in the
extension's store. Restore Window puts the frontmost window back to that frame when it belongs to
the same app. Restore Window is a command too, so pressing it again undoes the restore.
