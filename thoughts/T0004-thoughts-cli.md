---
id: T0004
title: "`thoughts` CLI for querying the thought history"
status: proposed
kind: decision
tags: [tooling, cli, memory, retrieval]
author: human:wes-cravens
recorded_by: ai:claude-opus-5-5
created: 2026-12-04
updated: 2026-12-04
parent:
supersedes: []
superseded_by: []
related: [T0001, T0003, T0005]
---

# T0004 — `thoughts` CLI for querying the thought history

> Provisional: this thought may be elaborated, reduced, or superseded by later thoughts.

## Summary

A small command-line tool called `thoughts` that reads the front matter of
every thought file and prints the **spawn tree** (T0005). Each thought appears
under the thought whose agent spawned the agent that recorded it. Siblings
appear in chronological order, and each line is colored to show whether a human
or an AI agent originated the thought.

## Context

The project owner asked for a CLI to query the thought history. At minimum it
should list thoughts in chronological order, highlight who originated each one,
and show the hierarchy that forms when agents spawn sub-agents that record
more thoughts (clarified in T0005).

## Details

### Implementation choice

- **Python 3, standard library only**, in a single executable file at `bin/thoughts`.
  It needs no installation or third-party packages.
- **Front-matter parsing:** a minimal parser written for the store's
  restricted YAML subset (`key: value` and `key: [a, b]`).
- **Source of truth:** the thought files themselves, found anywhere under
  `thoughts/`. Topic folders don't affect the tree.

### Basic behavior: `bin/thoughts` (equivalent to `bin/thoughts tree`)

```
T0002  2026-12-04 09:02  human:wes-cravens   Origin prompt and project premise     [exploring]
└── T0001  09:05  ai:claude-opus-5-5         Thoughts directory as memory store    [implemented]
T0003  2026-12-04 10:40  human:wes-cravens   Emergent topic directories            [implemented]
T0004  2026-12-04 11:15  human:wes-cravens   `thoughts` CLI                        [proposed]
└── T0005  11:31  human:wes-cravens          Spawn tree — thought provenance       [proposed]
    ├── T00xx  11:32  ai:researcher#b7       (sub-agent thought)
    │   └── T00yy  11:33  ai:critic#c2       (sub-sub-agent thought)
    └── T00zz  11:34  ai:researcher#d1       (second sub-agent)
```

- **IDs** are UUIDv7 (T0005). Each line shows the 8-character short form,
  and commands accept any unique fragment of an ID or a legacy `T####` alias.
- **Roots** (thoughts with no `parents`) are listed chronologically, and
  **children** are nested under their parent, also chronologically.
- **Ordering:** by the full `created` timestamp, then by ID if two match.
- **Originator highlighting:** a `human:` originator is shown bold green and
  an `ai:` originator bold cyan, with a different color for each agent name.
  The agent instance (`#b7`) appears in a muted color, so you can tell apart
  concurrent agents with the same name.
- **Dimming:** thoughts marked `superseded` or `abandoned` are dimmed.
- **Multiple parents:** the thought is nested under its first parent and
  shown as a `↳ also from <id>` cross-reference under each of the others.
- **Orphans:** if a thought's parent ID doesn't exist, it's shown as a root
  with a `⚠ missing parent T####` marker.
- **Color handling:** color is on automatically only when writing to a
  terminal, and `--no-color` or the `NO_COLOR` environment variable turns it off.

### Options (phased)

| Phase | Addition | Purpose |
|-------|----------|---------|
| 1 | `new` | **Create a thought** with the UUIDv7 ID, `created` timestamp, `parents`, `author`, and `agent` filled in, and print the new ID. A thinker can pass that ID to any sub-agent it spawns. Parent and agent default to the `THOUGHT_PARENT` and `THOUGHT_AGENT` environment variables |
| 1 | `tree [ID]` | Whole forest, or just the subtree under one thought |
| 1 | `--depth N` | Limit how deep the tree is printed |
| 1 | `migrate` | One-time run of the T0005 migration plan |
| 2 | `ancestry ID` | Print the chain from a thought up to its root (the reverse of `tree`) |
| 2 | `--flat` | Chronological list with no nesting (a timeline of all agents) |
| 2 | `--author human\|ai\|<name>`, `--agent`, `--status`, `--tag`, `--since` | Filter while keeping ancestors, so matches stay in context |
| 2 | `--by-topic` | The topic-folder view (T0003) |
| 2 | `show ID` | Print one thought |
| 2 | `--json` | Nested output for AI agents and scripts |
| 3 | `check` | Check front matter, parent references, cycles, and links |
| 3 | `index` | Regenerate `INDEX.md` and topic READMEs (needed once many agents are writing at once; see T0005) |

## Open questions

- Should the tool live at `bin/thoughts`, or somewhere else such as `tools/`?
- ~~Should `new` move into phase 1?~~ Yes. UUIDv7 IDs and timestamps can't
  reasonably be written by hand, so the viewer can't be useful until there's a
  reliable way to create correctly formed thoughts.

## Revision log

- 2026-12-04 — ai:claude-opus-5-5 — created as a proposal at the project owner's request
- 2026-12-04 — ai:claude-opus-5-5 — corrected the meaning of "tree": it is now the spawn tree (T0005),
  not the topic folders. The topic-folder view moved to `--by-topic`. Added `ancestry`, `new`, and orphan handling.
  Separated `author` and `recorded_by`.
- 2026-12-04 — ai:claude-opus-5-5 — aligned with the decided T0005: UUIDv7 IDs with short forms, the `parents` list
  with cross-references, and `new` plus `migrate` moved into phase 1.
