---
name: write-adr
description: Write or revise an ADR, a decision record in docs/adr. Use when a choice between named options is settled, or the user asks to record a decision.
---

An ADR records one choice between named options. Its reader is the one developer of this repo, months later. It fits on one screen, about 30 lines.

## Steps

1. Say the decision in one sentence: `Use <chosen>, not <rejected>, for <what>`. Done when the user has confirmed that sentence.
2. Check every fact against its source in this session: versions, dates, line counts, API names. Note which claims come from reading source and which from running something. Done when each number has a source you opened today.
3. Read the newest file in `docs/adr/` and match its shape. Write `docs/adr/YYYY-MM-DD-<decision-in-kebab-case>.md` with today's date.
4. Cut. Done when each sentence holds one fact, and removing any sentence would lose a reason, a cost or a limit.

## Shape

The file starts at the title. It has no frontmatter: the file name carries the date, and a record on main is accepted.

- `# <the sentence from step 1>`
- `## Context`: the need that forces the choice, then the options. Say what the options share, so the table shows only real differences.
- `## Decision`: the choice as an imperative of a few words, such as `Use Rune, not GPUI.` Then the table and its bullets.
- `## Consequences`: bullets for what the choice costs and which files a reversal would touch. The last bullet is `Revisit if <something observable>.`

## The table

One column per option, one row per property, a few words or a number per cell. Include:

- the rows the chosen option wins
- the rows the rejected option wins, so the record shows what was given up
- the rows where they are equal, when a reader would otherwise wonder
- the cost of each option to this repo

Three bullets follow the table: which rows decided it, what the rejected option wins and why that was not enough, and what was read but never built or run.

## Wording

- State the decision as choosing the winner: `Use Rune`. A record that says the app keeps what it has reads as no decision.
- Start with the verb: `Use Rune, not GPUI.`
- One fact per sentence, two sentences per bullet at most.
- Exact numbers and dates: `created 2026-10-22`, `about 1,360 lines`.
