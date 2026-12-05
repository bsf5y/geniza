+++
id = "01a2413e-f853-77a8-b829-6b4969500580"
title = "Engram topics nest wherever the structure is logical"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:29:35-06:00
formed_from = ["01a2413d-ecee-71dd-a55e-5d51e4430a96"]
links = [{ rel = "refines", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }, { rel = "refines", to = "01a240d9-e98e-7754-a971-31d7fa42a153" }]
tags = ["topology", "layout"]
+++

# Engram topics nest wherever the structure is logical

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Engram topics nest to any reasonable depth whenever that is the logical structure, e.g. `tooling/cli/` and
`tooling/git/hooks/`. Logic beats size: a one-engram leaf is fine if it sits where it belongs. `check` now
encourages nesting where a cluster appears, instead of pushing small topics upward.

## Details

- **`topic new PATH --parents`** creates missing intermediate topics. Each one is recorded as its own `topology`
  thought, with a placeholder description to replace in its README. Every path component must be kebab-case.
- **Suggestions (`check`)** are about structure, not size:
  - a tag shared by 3 or more engrams in a topic (or at the root), but not by all of them, prompts the suggestion
    to nest them in `<topic>/<tag>/`. Generic tags and existing subtopic names are excluded.
  - more than 12 current engrams in a topic → consider subtopics
  - an empty leaf topic → file engrams under it, or move them
  - more than 4 levels deep → consider flattening, or relations instead of nesting
  - Removed: "fewer than 2 engrams → merge upward". It discouraged logical leaves such as `git/hooks/`.
- **Applied:** `tooling/` is now `tooling/cli/` (the four CLI engrams) and `tooling/git/hooks/` (the pre-commit
  hook engram). Engrams were relocated unchanged, and each step is a recorded thought.
- **Left as suggestions:** the `meta/` clusters (`memory`, `provenance`). `meta/memory/` would be redundant,
  because all of `meta/` is about memory. `meta/provenance/` is the owner's call.

## Open questions

- Should `meta/` be split, and along which lines: provenance, topology, immutability, summaries?
