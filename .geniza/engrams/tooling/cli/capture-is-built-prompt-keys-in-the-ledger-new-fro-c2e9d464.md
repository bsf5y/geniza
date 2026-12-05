+++
id = "01a24677-a90f-706c-95d3-2449c2e9d464"
title = "Capture is built: prompt keys in the ledger, new --from-prompt, a tool log and content hash, and a once-per-turn Stop nudge"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:124e09dc-6822-467d-b38d-9e9299bd7201"
created = 2026-12-05T07:49:36-06:00
formed_from = ["01a2462f-2d0c-758b-a135-b99c4171c2c2"]
links = [{ rel = "refines", to = "01a2455a-7292-7288-ad69-c78d43327688" }, { rel = "supersedes", to = "01a24637-afe4-75da-8d8c-b5f09cf418fc" }]
+++

# Capture is built: prompt keys in the ledger, new --from-prompt, a tool log and content hash, and a once-per-turn Stop nudge

> Provisional: this may be elaborated, reduced, or superseded later.

## What was built

Decision `43327688`, all four build steps:

1. **Prompts in the ledger.** While recording is on, the prompt hook logs each prompt's text under a key
   (`p-` and six hex digits) and prints `geniza: this prompt is p-…` with a ready `new --from-prompt` command
   into the agent's context. The ledger is now created (and kept) mode 0600, since it holds prompt text. This
   reverses the earlier "time only, never its text" rule, as the decision says.
2. **`geniza new --from-prompt <key>`** copies the logged text as the body (kind defaults to `input`; `--body`
   conflicts; any other kind is refused) and logs an `input` ledger event linking the key to the thought.
3. **Tool log and content hash.** `geniza hook tool` (PostToolUse, matcher `Edit|MultiEdit|Write|NotebookEdit|Bash`)
   logs the paths file tools wrote, leaving out memory and paths outside the working tree, and whether Bash ran. The
   prompt hook takes a content hash every turn; the Stop hook takes one only when Bash ran. The hash is a digest
   of every path and its git blob ID, memory left out: tracked IDs from `add -u` in a scratch index, untracked IDs
   from `git hash-object` without `-w` (nothing enters `.git`; over 8 MiB and symlinks use size and mtime). The
   300 ms budget (`GENIZA_HASH_BUDGET_MS`) covers the whole computation, and git children are killed at the
   deadline.
4. **Stop check and `skip`.** A prompt is open when its turn changed something durable and it was neither recorded
   with `--from-prompt`, nor skipped (`geniza skip <key>… --reason`, a ledger event), nor followed by any item the
   session or its sub-agents recorded during the turn. In that case Stop returns `{"decision":"block",…}`, at
   most once per turn and never with `stop_hook_active`. SessionEnd logs the open keys. `orient` counts open
   prompts, and `sessions --unrecorded` lists them.

## Choices made while building

- **A path hashes the same whether tracked or not.** The first version hashed the scratch tree plus untracked
  paths by size and mtime. Its first live run nudged a `/commit` turn (`p-3ade6a`) that committed two new files:
  moving a file from untracked to tracked changed the hash with no content changed.

- **Matching items to a turn:** the turn window is [prompt, next prompt). Items are placed in it by their UUIDv7
  millisecond time, not `created`, which only has whole seconds and so could not tell turns apart.
- **Turn latency:** a Stop the check held back (`detail: nudge`) continues the turn, so latency runs to the Stop
  that let the agent go. This settles the "revisit" note under turn latency in `_TODO.md`.
- **Paths outside the working tree** (such as `/tmp` scratch files) are not durable changes for this project.
- **Open prompts are computed live** from the ledger and the store, so recording or skipping a prompt later
  settles it. The SessionEnd `keys` list is a record of what was open at the time.

Code: `cli/src/capture.rs`, `cli/src/commands/{hook,new,skip,sessions,orient,init}.rs`, `cli/src/ledger.rs`.
Tests: `capture_*` in `cli/tests/cli_extended.rs`, plus unit tests in `capture.rs`.
