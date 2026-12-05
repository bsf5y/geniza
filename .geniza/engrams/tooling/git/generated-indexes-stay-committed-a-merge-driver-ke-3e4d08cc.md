+++
id = "01a241c1-ad0e-774d-8bda-82373e4d08cc"
title = "Generated indexes stay committed; a merge driver keeps them conflict-free"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T09:52:21-06:00
formed_from = ["01a241c0-9bf7-73d3-9e8d-b4b8a6c6b179"]
links = [{ rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }]
tags = ["git", "indexes", "review"]
+++

# Generated indexes stay committed; a merge driver keeps them conflict-free

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

`INDEX.md` files and topic READMEs stay committed, so a fresh clone and a hosted repository show them. They never
conflict: `.gitattributes` gives them the `recall` merge driver (`bin/recall merge-driver`), and
`bin/hooks/post-merge` runs `bin/recall index` afterwards (review finding M4; the human chose "keep, merge=ours"
in `a6c6b179`).

## Details

- **`INDEX.md`:** the driver keeps our side, exactly like `merge=ours`; the post-merge hook rebuilds it.
- **Topic READMEs:** plain `ours` would silently drop a description edited on the other branch, so the driver
  keeps our generated listing and merges the hand-written description (above the marker) three ways with
  `git merge-file`. A genuine description conflict is left with conflict markers for a human.
- **Scope:** `thoughts/INDEX.md`, `engrams/INDEX.md`, `engrams/*/**/README.md`. The hand-written
  `engrams/README.md` is not covered.
- **Per clone:** `git config merge.recall.driver 'bin/recall merge-driver %O %A %B %P'` and the post-merge hook
  symlink. `check` warns when either is missing.
- **Rebases** use the same attributes, so they don't conflict on these files either. Run `bin/recall index`
  afterwards.
