+++
id = "01a24121-6134-7198-8a19-7f1c6b13ca41"
title = "recall: one CLI to record and query thoughts and engrams"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T06:57:16-06:00
updated = 2026-12-04T07:06:45-06:00
formed_from = ["01a2411f-d089-7598-bae7-252cdb8d0776"]
links = [{ rel = "refines", to = "01a240dd-6fe4-78ec-b0b9-552bb2953f21" }, { rel = "depends-on", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }]
tags = ["tooling", "cli", "recall"]
+++

# recall: one CLI to record and query thoughts and engrams

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

`bin/thoughts` was renamed to `bin/recall` and gained query commands, so one tool now records and queries both
working memory (thoughts) and episodic memory (engrams).

## Details

- **`search [TERMS…]`** searches both realms. Every term must match. Hits are ranked title > tags/aliases/kind >
  body, and each shows a body snippet. Filters:
  - `--thoughts` or `--engrams`
  - `--kind`, `--status`, `--tag`
  - `--author human|ai|NAME`
  - `--topic PATH` (that subtree)
  - `--rel REL[:ID]` (engrams with that outgoing relation)
  - `--under ID` (everything descending by provenance)
  - `--since` and `--until` (ISO prefixes)
  - `--limit`

  With no terms, it lists the filtered items chronologically. `--json` gives structured records for agents.
- **`show ID`** works for any thought or engram. It lists:
  - file, parent, formed-from, revises, and summarizes references
  - outgoing links and backlinks, with inverse names
  - children and the engrams formed from it
  - revisions

  `--body` adds the body and `--json` gives structured output. `engram show` remains as an alias.
- **`ancestry ID`** shows the first-source chain back to a root, then lists every other ancestor reachable
  through extra parents, `revises`, `formed_from`, or `summarizes`.
- All recording, topology, `check`, and `index` commands work as before.
- Tested on the real store (read-only queries) and in a temporary store.

## Open questions

- Should search support ranking by recency, or regular expressions?
- ~~Should `recall` read the future thought archive too? See the compaction decision.~~
  **Resolved 2026-12-04:** Moot: there is no archive, because source material is never deleted, so recall always searches everything.
