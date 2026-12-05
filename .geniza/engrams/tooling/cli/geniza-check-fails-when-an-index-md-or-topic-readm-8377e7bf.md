+++
id = "01a245b0-7dfe-7014-b76e-6f0d8377e7bf"
title = "geniza check fails when an INDEX.md or topic README differs from a fresh geniza index"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:f47f27ef-946c-4f85-aa0c-777d8ceafe04"
created = 2026-12-05T04:12:04-06:00
formed_from = ["01a245b0-607b-7649-ac6a-a7a819abaa0e", "01a24597-8fb4-7132-a220-0c815b8bfeca"]
links = [{ rel = "relates-to", to = "01a240d9-e98e-7754-a971-31d7fa42a153" }]
tags = ["index", "check"]
+++

# geniza check fails when an INDEX.md or topic README differs from a fresh geniza index

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Answers `fa42a153#c22206` (yes), as corrected in `5b8bfeca`, which withdrew the "moot" resolution `d4ad9d2e`.
`geniza check` should fail when any `INDEX.md`, or the generated part of a topic README, differs from what
`geniza index` would write now. Not yet built.

## Details

- **Why:** `INDEX.md` is regenerated on every write, but it can still go stale unnoticed: through a merge, a hand
  edit, a write by an out-of-date binary, or a file added outside geniza (review `277d0712`, finding B8).
- **How:** render the index in memory and compare it with the files, instead of checking paths and links one by
  one; the comparison catches broken paths and links as a consequence. The pre-commit hook then catches it.
- **Tracked with D3** in `_TODO.md` (rendered pages), which covers B8.
