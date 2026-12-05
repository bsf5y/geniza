+++
id = "01a24185-b9fe-735c-9f57-e7d8b2342a1b"
title = "D2: thought files are named time-short-slug, engram files slug-short"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T08:46:52-06:00
formed_from = ["01a24179-7cfe-76d5-9e48-d8bd4e4c5e86"]
links = [{ rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }, { rel = "relates-to", to = "01a240d9-e98e-7754-a971-31d7fa42a153" }]
tags = ["memory", "conventions", "migration", "review"]
+++

# D2: thought files are named time-short-slug, engram files slug-short

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Thought files are `thoughts/YYYY/MM-DD/<HHMMSS>-<short>-<slug>.md`; engram files are
`engrams/<topic>/<slug>-<short>.md`. `<short>` is the last 8 hex characters of the UUID, the ID the tools print.
All existing files were renamed with their content unchanged, in the same commit as the D1 migration
(review decision D2, accepted in `9dbf923a`).

## Context

Every name used to start with the 36-character UUID, so a file explorer or sidebar showed `01a240d2-3993-…` for
every file and cut off the slug (review finding B3).

## Details

- **Thoughts lead with the time** (`HHMMSS` of `created`, in its own offset), so a day's directory lists in
  chronological order; the review suggested `HHMM`, and seconds keep the order stable when several thoughts are
  recorded in the same minute. The short ID follows, then the slug.
- **Engrams lead with the slug,** so a topic directory reads by subject; the short ID ends the name.
- **Names are canonical and derived:** `bin/recall index` renames any file whose name differs (content
  untouched), and `check` warns about it.
- **Prerequisite:** `check` matches a moved file by its front matter `id`, not its base name (defect 8), so the
  renames are relocations, not deletions.
- **Known consequence:** bodies written before the rename that link to files by path (the summaries' digests,
  and engram `8375e982`) now point at old names. Those bodies are immutable. The old names contain the full UUID,
  so the planned rendered layer (D3) can resolve them; refreshed summaries get current links.
