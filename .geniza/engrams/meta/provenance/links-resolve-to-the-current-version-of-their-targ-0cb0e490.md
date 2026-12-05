+++
id = "01a2418b-ef7e-710c-b2a8-48560cb0e490"
title = "Links resolve to the current version of their target"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T08:53:39-06:00
formed_from = ["01a24179-7cfe-76d5-9e48-d8bd4e4c5e86"]
links = [{ rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }]
tags = ["memory", "relations", "review"]
+++

# Links resolve to the current version of their target

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

A relation keeps naming the exact version it was made to, but the store resolves "the current version of X"
(`latest`: follow superseded-by to the newest version). `show`, backlinks, and `search --rel` use it, and the
literal target is still shown (review finding M2).

## Details

- **`show`** prints the literal target and, when it has been superseded, `now <current version>`; `--json`
  adds `current` to such links.
- **Backlinks** on the current version include links to its earlier versions, marked with the version they
  name (`via` in JSON), so backlinks no longer split across versions.
- **`search --rel REL:ID`** matches a link whose literal target or current version matches `ID`.
- **`supersedes` is exempt:** it always means the literal version, so a new version is never its own backlink.
- **If versions fork** (two versions supersede the same one), `latest` picks the newest.
