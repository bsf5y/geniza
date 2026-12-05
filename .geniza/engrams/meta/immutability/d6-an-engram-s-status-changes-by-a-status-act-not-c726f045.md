+++
id = "01a2418a-a78f-7106-80fc-0c34c726f045"
title = "D6: an engram's status changes by a status act, not a new version"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T08:52:15-06:00
formed_from = ["01a24179-7cfe-76d5-9e48-d8bd4e4c5e86"]
links = [{ rel = "relates-to", to = "01a24136-ddde-72ec-9e3b-799c523ae848" }, { rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }]
tags = ["memory", "immutability", "review"]
+++

# D6: an engram's status changes by a status act, not a new version

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

`bin/recall engram status ID STATUS --parent INPUT` records a `status` thought (`subject`, `sets`). An engram's
effective status is the one set by its latest status thought, else its stored status; *superseded* still takes
precedence. No new version is needed to move from `decided` to `implemented` or to abandon an engram (review
decision D6, accepted in `9dbf923a`; answers model finding M1).

## Context

Before this, any status change meant `engram supersede` with the whole body repeated, multiplying near-identical
versions.

## Details

- **Derived like links:** the engram file never changes; `show`, `search --status`, the indexes, and
  `questions` all use the effective status.
- **Rules:** only settable statuses (`exploring`, `proposed`, `decided`, `implemented`, `abandoned`); setting
  the current status is refused; a superseded version is refused (set the newest one); a later
  `engram supersede` starts from the effective status unless `--status` is given.
- **Validation:** `check` requires a status thought's subject to be an existing engram and `sets` to be a
  settable status.
