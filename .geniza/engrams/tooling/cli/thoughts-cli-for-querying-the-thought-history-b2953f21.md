+++
id = "01a240dd-6fe4-78ec-b0b9-552bb2953f21"
aliases = ["T0004"]
title = "`thoughts` CLI for querying the thought history"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T05:43:03-06:00
updated = 2026-12-04T06:57:16-06:00
formed_from = ["01a240dc-f452-7d56-9651-4d0f7783b1e6"]
links = [{ rel = "relates-to", to = "01a240d2-3993-7f96-91bb-ad138375e982" }, { rel = "relates-to", to = "01a240d9-e98e-7754-a971-31d7fa42a153" }, { rel = "relates-to", to = "01a240e1-8352-72d8-a10f-1fa88650fc9e" }, { rel = "relates-to", to = "01a240f3-606c-7781-a116-022f2394f9ed" }]
tags = ["tooling", "cli", "memory", "retrieval"]
+++

# `thoughts` CLI for querying the thought history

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

> **Update:** the CLI is now `bin/recall` and adds `search`, `show`, and `ancestry`. The names `bin/thoughts`
> below are historical.

> **Update (`ce150f54`):** the CLI now manages both realms:
> - thoughts: `tree`, `new`, `revise`
> - engrams: `engrams`, `engram new|show|link|unlink|move`
> - topology: `topic new|rename|move`
> - shared: `check` and `index`
>
> The earlier `topics` and `classify` commands (from the superseded organic-topology design) were removed.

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
- **Ordering:** by ID. A UUIDv7 contains its creation time, so ID order is chronological order.
- **Revisions:** a revision node appears with a `✎` under the input that caused it,
  followed by `→ revises <ids>`. Each revised thought gets a one-line `✎ revised N×: <ids>` summary.
  `--expand-revisions` shows one marker per revision, interleaved chronologically,
  and `--no-revisions` hides them all.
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
| 1 | ~~`migrate`~~ | ~~One-time run of the T0005 migration plan~~. Ran as one-off scripts instead |
| 1 | `revise TARGET… --parent INPUT` | Record a revision node for thought(s) edited in place, and bump their `updated` |
| 1 | `--no-revisions`, `--expand-revisions` | Control how revisions are shown |
| 1 | `topics [--thoughts]` | Render the topology DAG (replaces the planned `--by-topic`) |
| 1 | `topic new / rename / move`, `classify` | Topology changes, each recorded as a thought or revision; directories follow automatically |
| 1 | `check` | Validate both DAGs and the layout; suggest topology changes. Moved up from phase 3 |
| 2 | `ancestry ID` | Print the chain from a thought up to its root (the reverse of `tree`) |
| 2 | `--flat` | Chronological list with no nesting (a timeline of all agents) |
| 2 | `--author human\|ai\|<name>`, `--agent`, `--status`, `--tag`, `--since` | Filter while keeping ancestors, so matches stay in context |
| 2 | ~~`--by-topic`~~ | ~~The topic-folder view~~. Became the `topics` command |
| 2 | `show ID` | Print one thought |
| 2 | `--json` | Nested output for AI agents and scripts |
| 3 | ~~`check`~~ | ~~Check front matter, parent references, cycles, and links~~. Implemented in phase 1 |
| 1 | `index` | Regenerate `INDEX.md` and topic READMEs (needed once many agents are writing at once; see T0005). Moved up from phase 3 |
| later | `tap` | **Note to ourselves:** connect thinkers outside this repo (other tools and machines, outside our "consciousness") to the mind. An external tool would attach to a parent thought ID, receive the ID and agent context it needs, and send back thoughts that get recorded as children of that parent. Deferred until the internal tooling is solid |

## Open questions

- ~~Should the tool live at `bin/thoughts`, or somewhere else such as `tools/`?~~ It lives at `bin/thoughts`.
- ~~Should `new` move into phase 1?~~ Yes. UUIDv7 IDs and timestamps can't
  reasonably be written by hand, so the viewer can't be useful until there's a
  reliable way to create correctly formed thoughts.
