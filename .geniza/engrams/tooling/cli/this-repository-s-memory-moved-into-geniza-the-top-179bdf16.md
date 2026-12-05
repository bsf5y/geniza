+++
id = "01a24426-f4b6-709a-99b3-1970179bdf16"
title = "This repository's memory moved into .geniza/; the top-level layout is no longer discovered"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:2554a95d-560b-4eaa-b929-57d8f09e7fd0"
created = 2026-12-04T21:02:13-06:00
formed_from = ["01a24424-0c85-7579-82f9-a9b83eb30722"]
links = [{ rel = "refines", to = "01a2441e-2e36-75ec-815c-ebe875ee0a86" }]
tags = ["geniza", "embedding", "layout"]
+++

# This repository's memory moved into .geniza/; the top-level layout is no longer discovered

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

geniza's own repository now uses the same layout as every host: memory, baseline, `.gitattributes`, and hooks live
in `.geniza/`. Discovery looks only for `.geniza/` (or `$GENIZA_DIR` / `$MEMORY_DIR`), so a host's own `thoughts/`
directory can never be mistaken for memory, and `geniza init` no longer refuses projects that have one.

## Context

Formed from the human's go-ahead (3eb30722) on the open question in 75ee0a86.

## Details

- Moved with `git mv`, byte-identical: `thoughts/`, `engrams/`, `.memory-baseline`, `.gitattributes`, and
  `bin/hooks/` → `.geniza/{thoughts,engrams,.memory-baseline,.gitattributes,hooks}`. `check` passes: the HEAD
  comparison is relative to the memory root, so the move reads as additions. Links inside memory only reach other
  memory files, the INDEX files, `.memory-baseline`, and `.gitattributes`, which all moved together, so none broke.
- `check --history` is now relative to `.geniza/`, so commits before the move (which touched top-level
  `thoughts/` and `engrams/`) are outside what it audits; they were audited by pre-push before the move.
- The merge-driver command is chosen by what the project ships, not by layout: a project with `bin/geniza` (this one)
  gets `bin/geniza merge-driver …`; any other gets `geniza merge-driver …` from PATH.
- This repository's hooks (`.geniza/hooks/`) keep running `$root/bin/geniza`; `bin/geniza setup` relinked
  `.git/hooks/*` to them (the old links into `bin/hooks/` were dangling, so they were replaced).
- Tests: the real-memory parity copy reads `.geniza/`; the golden sanitizer now also normalizes a digest written
  quoted (all digits), which the moved content happened to produce.
- Another session's engrams in `meta/prior-art/` (written just before the move) moved with `engrams/` and were left
  uncommitted for that session.
