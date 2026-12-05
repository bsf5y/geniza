+++
id = "01a2449f-3b72-77cf-afb0-c737b1563461"
title = "The SessionStart hook puts the orient overview into the agent's context"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:4942d549-b89b-494a-a96a-6b3dc9139ea5"
created = 2026-12-04T23:13:35-06:00
formed_from = ["01a2449f-3b3e-715b-ba05-85afade1b5cc"]
links = [{ rel = "refines", to = "01a24422-8301-7141-a21b-7a174c4300ea" }, { rel = "supersedes", to = "01a24496-6770-749e-a79d-59e569d63121" }]
tags = ["hooks"]
+++

# The SessionStart hook puts the orient overview into the agent's context

> Provisional: this may be elaborated, reduced, or superseded later.

## What

`geniza hook session-start` now prints the `orient` overview (no colors) after the recording canary, under a
header saying the agent need not run `orient` again. This closes the "load memories at session start" gap from
the prior-art comparison (engram `4c4300ea`), first step only: pinned engrams are not part of it.

## Why

Reading memory depended on the agent obeying AGENTS.md and running `orient`. Memory that is never read is worth
nothing, and the hook already ran at every session start.

## Details

- Printed on `startup`, `clear`, `compact`, and missing or unknown sources (a skip-list: an unexpected source
  costs a duplicate overview, never a missing one).
- Skipped on `resume` and `fork` (both documented SessionStart sources; fork covers `--fork-session`, `/fork`,
  `/branch`, and backgrounding), whose transcripts already carry the overview, unless Claude Code's
  `seconds_since_last_response` is an hour or more: other sessions may have recorded memory since, and the
  Claude Code docs say SessionStart reruns on resume so hooks can refresh their context.
- Not verified by test: that a fork's transcript actually contains the parent's overview (the docs don't say).
- Errors from `orient` are ignored: the hook still never fails.
- On this store the output is about 4.4 KB, well inside the hook context limit.
- AGENTS.md and `cli/templates/agents.md` keep "run orient" for clients without the hook, noting that Claude Code
  already has it in context; `cli/README.md` documents the overview.
- Tested in `hooks_log_sessions_print_the_canary_and_export_the_session`.
