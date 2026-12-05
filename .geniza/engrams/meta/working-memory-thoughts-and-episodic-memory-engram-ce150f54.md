+++
id = "01a24117-34a6-754c-9e56-06b7ce150f54"
title = "Working memory (thoughts) and episodic memory (engrams)"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T06:46:09-06:00
updated = 2026-12-04T06:57:16-06:00
formed_from = ["01a2410d-d832-7518-bf34-4d146b8cd5ea"]
links = [{ rel = "supersedes", to = "01a24109-2ed6-76e3-95bf-3a4b5c4f6cda" }, { rel = "refines", to = "01a240d2-3993-7f96-91bb-ad138375e982" }, { rel = "relates-to", to = "01a24109-2e5f-76cc-acd4-64f59b96aedb" }]
tags = ["memory", "engrams", "topology"]
+++

# Working memory (thoughts) and episodic memory (engrams)

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Memory has two parts:

- **Thoughts** are *working (sequential) memory*: the dated stream of thinking.
- **Engrams** are *episodic memory*: durable records of what was concluded.

Only engrams are organized topically. Their directory tree is the core topology, and typed links add further
structures on top of it.

## Context

The owner clarified that "topology" was meant for episodic memory, not for the thought stream. Before that, thoughts
had been organized into topics (`5c4f6cda`, now superseded).

## Details

- **Thoughts** live in `thoughts/YYYY/MM-DD/`.
  - Kinds: `input`, `note`, `question`, `revision`, `topology`.
  - They form a DAG through `parents`. A reply may answer an engram, so a thought's parent can be an engram
    ("recall").
- **Engrams** live in `engrams/<topic>/…`.
  - Kinds: `concept`, `decision`, `outcome`, `implementation`, `artifact`, `note`.
  - `formed_from` names the thought(s) that produced an engram. Only thoughts may form engrams.
- **Provenance DAG:** `parents`, `revises`, and `formed_from` together must be acyclic, and every write is checked.
- **Core topology:** directories under `engrams/`, each a topic with a README description. The core is a tree, the
  most resilient structure, and is changed only with `topic new|rename|move`. Each such change records a
  `topology` thought.
- **Further structure:** `links: [relation:<engram id>]`, from a controlled vocabulary:
  - acyclic (hierarchical): `part-of`, `refines`, `depends-on`, `example-of`, `supersedes`
  - may cycle (associative): `contradicts`, `relates-to`

  Each acyclic relation is checked on its own. Adding a relation type is a recorded decision.
- **Every act is a thought:**
  - linking, unlinking, or moving an engram → a revision thought
  - forming an engram → the engram itself, attached under its source thought
- **Migration:** the 8 outcome thoughts became engrams with their IDs unchanged. The topic thoughts became `topology`
  thoughts.

## Open questions

- ~~Should the CLI be renamed (e.g. `bin/memory`), now that it manages both thoughts and engrams?~~
  Yes: it is now `bin/recall`.
- ~~Should thoughts eventually *decay*, e.g. be summarized into engrams and archived?~~
  All are kept for now; designs must allow future compaction (see the compaction decision).
