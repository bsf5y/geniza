+++
id = "01a2461f-bcd1-73b2-a8c3-bd5179ee5154"
title = "geniza commit commits new memory alone as mem: record …; the Stop hook runs it every turn"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:61f5ede5-8296-4b90-81c8-3df76932b66d"
created = 2026-12-05T06:13:34-06:00
formed_from = ["01a2461a-205a-776b-b4be-db4527fdb6a6"]
links = [{ rel = "refines", to = "01a245fe-f3ef-778e-9c4c-71499f56793d" }, { rel = "supersedes", to = "01a2461d-7a3c-7354-b2c2-decead441031" }]
+++

# geniza commit commits new memory alone as mem: record …; the Stop hook runs it every turn

> Provisional: this may be elaborated, reduced, or superseded later.

`geniza commit` (cli/src/commands/commit.rs) commits new memory in a commit of its own, with a Conventional
Commits `mem:` message (engram 9f56793d):

- **Subject:** `mem: record <input title>` when exactly one input thought is new (the `Input:` prefix dropped,
  first letter lowercased), else a count (`mem: record 2 thoughts and 1 engram`); cut to 72 characters.
- **Body:** one line per new item, thoughts then engrams, `- <short> <kind>: <title>` (`engram/<kind>` for
  engrams), each cut to 120 characters, so `committed` accepts it.
- **What goes in:** only when a new memory file exists. It regenerates the indexes, then commits every change
  under `thoughts/`, `engrams/`, `artifacts/` with `git commit --only`, so other staged work stays staged and out.
  Moves (an `engram move`, a topic rename) go in. Hand edits are left out and reported: a README or TEMPLATE
  whose text above the generated part differs from HEAD (all of it, for one with no generated part, such as
  `thoughts/README.md`). Holds the memory write lock.
- **Refuses (exit 0, reason on stderr):** recording off, a merge/rebase/cherry-pick/revert in progress, detached
  HEAD, or any `geniza check` error (`hard_errors`, which include edited or deleted memory): the pre-commit hook
  would reject the commit anyway, and nothing gets staged.
- `--dry-run` prints the message.

This repository's `.claude/settings.json` runs it as a second `Stop` hook, so memory is committed at the end of
every turn; agents commit only code. `geniza init` does not add it: auto-committing is a per-project choice.
