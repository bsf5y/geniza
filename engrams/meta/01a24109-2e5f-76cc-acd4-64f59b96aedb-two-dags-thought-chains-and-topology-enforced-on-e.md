---
id: 01a24109-2e5f-76cc-acd4-64f59b96aedb
aliases: []
title: "Two DAGs: thought chains and topology, enforced on every write"
kind: decision
status: implemented
author: ai:claude-opus-5-5
agent: claude-code:9efb2654-907f-4966-910b-ec2519e3c091
created: 2026-12-04T06:30:50-06:00
updated: 2026-12-04T06:46:09-06:00
parents: []
revises: []
formed_from: [01a24108-2d86-7272-93e9-3dbb7d2f5d92]
links: []
tags: [provenance, topology, schema]
---

# Two DAGs: thought chains and topology, enforced on every write

> Provisional: this thought may be elaborated, reduced, or superseded by later thoughts.

## Summary

The store holds two directed acyclic graphs, and `bin/thoughts` refuses any write that would add a cycle to either:

- **Thought chains** (provenance): `parents`, `revises`, ~~`supersedes`~~ *now `formed_from`*
- ~~**Topology**: `topics` edges between topics~~ *Superseded: the core topology is now the `engrams/`
  directory tree, and each acyclic link relation is checked separately (see the working/episodic memory decision).*

## Details

- **Enforcement.** Every mutating command (`new`, `revise`, `topic …`, `classify`) builds the new state in memory,
  validates both graphs, and only then writes. A rejected write prints the cycle as a path.
  `bin/thoughts check` validates the whole store, catches hand edits, and exits 1 on errors.
  `index` refuses to run on an invalid graph.
- **Classification is not in either cycle check.** A plain thought's `topics` (its classification) links the two
  graphs but is excluded from both checks. This was discovered while migrating, not designed up front. With all
  edge types in one graph, the founding input could not be classified under `meta`. The reason: `meta` was created
  by a later reply, and that reply descends from the founding input. That edge points forward in time, which is
  exactly what organic reorganization requires: old thoughts get classified under topics that emerged later.
- **Multiple parents are allowed in both graphs.** That is what makes them DAGs rather than trees. Views draw each
  node under its first parent and show any other parents as `↳` cross-references.
- **Other errors that block writes:**
  - a `topics` entry that isn't a topic
  - a revision that revises a revision
  - `revises` on a thought that isn't a revision
  - two topics that map to the same directory

## Open questions

- Should a git pre-commit hook run `bin/thoughts check`, so that hand edits can't be committed as cycles?
