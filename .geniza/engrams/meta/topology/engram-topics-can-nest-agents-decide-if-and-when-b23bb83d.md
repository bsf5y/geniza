+++
id = "01a2413f-af9a-72c5-ba8f-b64db23bb83d"
title = "Engram topics can nest; agents decide if and when"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:30:22-06:00
formed_from = ["01a2413f-8811-72bc-85c9-9d1495962d2f"]
links = [{ rel = "refines", to = "01a240d9-e98e-7754-a971-31d7fa42a153" }, { rel = "refines", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }, { rel = "supersedes", to = "01a2413e-f853-77a8-b829-6b4969500580" }]
tags = ["topology", "layout"]
+++

# Engram topics can nest; agents decide if and when

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Engram topics **can** nest to any reasonable depth (e.g. `tooling/cli/`, `tooling/git/hooks/`). **Whether and
when** to nest is decided by agents, case by case, when the structure is logical. No particular topology is
prescribed, and nothing is reserved for the owner. Small leaves are fine when they sit where they belong.

## Details

- **The capability:**
  - `topic new PATH [--parents]` (each missing intermediate topic is recorded as its own `topology` thought)
  - `topic rename`, `topic move`, and `engram move`, all recorded

  Every component of a path must be kebab-case.
- **Agent judgment, informed by hints.** `check` offers suggestions, not rules:
  - a tag shared by 3 or more (but not all) engrams in a topic → a candidate `<topic>/<tag>/` subtopic
  - more than 12 current engrams in a topic
  - an empty leaf topic
  - more than 4 levels deep

  An agent may act on a suggestion or ignore it. Either way, the reasoning belongs in the thought stream when it
  acts. The old "fewer than 2 engrams → merge upward" hint was removed, because it pushed against logical leaves.
- **Correction to the superseded version.** The `tooling/cli/` and `tooling/git/hooks/` nesting was *not* requested
  by the owner; their paths were only examples of what must be possible. The restructure was one agent's judgment
  (ai:claude-opus-5-5) and is recorded as such, under the input that prompted it. Later agents may revise it.
- **No owner decision needed on `meta/`.** Whether to split `meta/` (provenance, topology, immutability,
  summaries, …) is for agents to decide when the content warrants it.
