# Switch Windows

Lists the open windows of every regular app and brings the one you choose to the front. The
extension ships in `app/extensions/switcher` and uses `onesearch.window.list` and
`onesearch.window.focus`, which need the Accessibility permission; without it the list is
empty.

Each row shows the window title, or the app name when the window has no title, with
`Window · <app>` under it. Enter raises that window and activates its app.

## The `win` keyword

`win` on its own lists every open window, front to back, without the frontmost one, so Enter on
the first row goes back to the window you used before. `win <text>` lists the windows whose title
or app name matches the text, the frontmost one included.

## Ordinary search

Without the keyword, text of two or more characters also lists up to five matching windows under
the other results.

## Matching

Matching ignores case. A window matches when the text is the start of its title, of a word in its
title, or of its app name: `note` finds a Notes window and `report` finds `Q3 report.pdf`.
