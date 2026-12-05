+++
id = "01a24188-0d90-7201-b227-424afc5f7dea"
title = "D5: immutability is audited over git history from a baseline commit"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T08:49:25-06:00
formed_from = ["01a24179-7cfe-76d5-9e48-d8bd4e4c5e86"]
links = [{ rel = "relates-to", to = "01a24136-ddde-72ec-9e3b-799c523ae848" }, { rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }]
tags = ["immutability", "git", "hooks", "review"]
+++

# D5: immutability is audited over git history from a baseline commit

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

`bin/recall check --history` audits every commit after the baseline in `.memory-baseline`: modifying a memory
file, or deleting one without adding the identical blob elsewhere in the same commit, is an error. A new
`bin/hooks/pre-push` hook runs it; CI should too (review decision D5, accepted in `9dbf923a`).

## Context

`check` compared memory only with `HEAD`, so an edit committed with `--no-verify`, from a clone without the hook,
or inside a merge was invisible once committed (review defect 8).

## Details

- **Baseline:** the D1/D2 migration commit `c86270a`. Earlier history holds edits made before memory became
  immutable and the one sanctioned migration (D1, `de61cdd1`), so it is not audited.
- **Relocations pass** when the same blob is added in the same commit; files are also matched by `id` in the
  `HEAD` comparison, so renames are not deletions.
- **Merges** are diffed against their first parent (`--diff-merges=first-parent`), so an edit made while
  resolving a merge is caught.
- **The D1 allowance was removed** from `bin/recall` in the same commit: nothing after the baseline needs it.
- **Hooks:** pre-commit runs `check`; pre-push runs `check --history`. Both are installed by symlink per clone,
  and `check` warns when either is missing.
