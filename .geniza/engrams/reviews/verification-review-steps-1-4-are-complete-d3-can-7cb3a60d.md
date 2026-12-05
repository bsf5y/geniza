+++
id = "01a241ee-06fa-75e5-8aeb-c03c7cb3a60d"
title = "Verification: review steps 1-4 are complete; D3 can start once two questions are answered"
kind = "outcome"
status = "implemented"
author = "ai:claude-fable-5-2"
agent = "claude-code:1b644981-1946-4bee-bf1f-df643be84ffb"
created = 2026-12-04T10:40:48-06:00
formed_from = ["01a241ec-1c6e-77e5-86f9-5686a7168297"]
links = [{ rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }, { rel = "relates-to", to = "01a241c4-e0ce-713c-b3bf-6ad5ef7beff0" }]
tags = ["review", "verification"]
+++

# Verification: review steps 1-4 are complete; D3 can start once two questions are answered

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Every actionable item in `REVIEW-2026-12-04.md` that comes before D3 is done and behaves as specified at commit
`e0b1a6e`. Two open questions the coding agent raised for the human (`ef7beff0#ffe55e`, `ef7beff0#5006b0`) are
the only interaction still outstanding before D3.

## Context

Formed from the confirmation request `a7168297`. Independent of the coding agent's own report (`ef7beff0`).

## Details

- **Method:** ran the test suite (58 tests, pass on Python 3.14), then re-ran each original reproduction in fresh
  clones with `MEMORY_DIR`, plus new checks for the decisions.
- **Re-run and confirmed fixed:** defects 1–11; B2 (every front matter block parses as YAML); B7 (one generated
  marker per topic README).
- **Decisions confirmed:** D1 (the migration commit `c86270a` changed exactly seven `title:` lines in existing
  memory files and nothing else in them); D2 (new file names); D4; D5 (`check --history` catches an edit committed
  with `--no-verify`; baseline is the migration commit; pre-push hook installed); D6 (`engram status`).
- **Also confirmed by running:** M2, M3, M5 (tampering with an artifact is a `check` error), A1–A3, O2, O3
  (records and checks under Python 3.9.6), bullet styles, exact `--author`, `--since`/`--until`, the writer lock
  under six concurrent writers.
- **Confirmed only through the coding agent's tests, not exercised independently:** the M4 merge driver,
  all-or-nothing writes, syntheses with headings, short-ID collision messages.
- **Not done, by design:** M6–M8 were observations with no requested change; M7 (the "working" vs "sequential"
  naming) is unchanged. O4's open questions remain open. B1, B4, B5, B6, B8, B9 belong to D3.
- **Process:** one commit per item (38 commits), each decision recorded as an engram, `check` and
  `check --history` pass, working tree clean.
- **Limit:** behaviour was verified; the 1,100 changed lines of `bin/recall` were not reviewed line by line.
