+++
id = "01a2455a-7292-7288-ad69-c78d43327688"
title = "Capture logs prompts in the ledger, detects durable changes per turn, and nudges at Stop"
kind = "decision"
status = "exploring"
author = "ai:claude-opus-5-5"
agent = "claude-code:26d0d50a-d532-4c19-b965-e1ac2f4d6f1c"
created = 2026-12-05T02:38:05-06:00
formed_from = ["01a2455a-725d-742f-b47e-4943792fae1e"]
links = [{ rel = "refines", to = "01a24422-8301-7141-a21b-7a174c4300ea" }, { rel = "supersedes", to = "01a244c7-6bbf-7000-ba9f-79507cddce2d" }]
+++

# Capture logs prompts in the ledger, detects durable changes per turn, and nudges at Stop

> Provisional: this may be elaborated, reduced, or superseded later.

Revises the Automatic capture proposal (_TODO.md). The previous version kept step 1 as "record every human
prompt word for word as an input thought"; this version replaces it and makes steps 2 and 3 concrete.

## 1. Prompts go into the ledger, not into thoughts

Every prompt is logged word for word in the per-clone session ledger (never committed). The agent turns a prompt
into an input by reference: the `prompt` hook prints a short key into the agent's context, and
`geniza new --kind input --from-prompt <key>` copies the text, so the input is word for word by construction.

Why not record every prompt as an input thought:
- Thoughts are committed and immutable: every "yes", "continue" and `/commit` would stay forever. That is
  claude-mem's noise in the one store that can't be pruned, against "don't record reflex activity".
- A pasted secret would be committed automatically into a store that forbids deletion.
- A hook can't choose a parent, write a title, or merge a follow-up into one input, and it would duplicate the
  inputs the agent records by hand.

## 2. Durable changes are detected per turn, cheaply

- First signal: a `PostToolUse` tool log of the paths Edit/Write/NotebookEdit touched and whether Bash ran.
- Fallback, only when Bash ran: a working-tree content hash, the git tree ID of the current contents, taken at
  the `prompt` hook and the `stop` hook from a scratch copy of the index with `.geniza/` removed and
  `git add -u` (tracked files only), plus untracked paths with size and mtime. A commit doesn't change it, so
  `/commit` turns don't trigger; hashes of `git status` or `git diff HEAD` would.
- Untracked contents are left out because `git add` writes blobs into `.git/objects` even with a scratch index;
  a large untracked file would be copied into `.git` every turn it changed.
- Cost equals `git status` (lstat per tracked file, untracked directory walk, index copy), twice per turn:
  ~0.05 s here, hundreds of ms at ~100k files, seconds on large monorepos. Use `core.fsmonitor` when present
  (untested with a scratch index); past ~300 ms record "unknown" and rely on the tool log.

## 3. The gap check nudges at Stop, per turn

- Trigger: the turn changed something durable, and its prompt was neither made into an input nor has any
  thought descending from it. Act thoughts count, not only engrams.
- Name the specific prompts.
- "Nothing to record" is a ledger event (`geniza skip <key> --reason …`), not a committed thought.
- The `stop` hook returns `{"decision":"block","reason":"…"}`; with `stop_hook_active: true` it always lets the
  agent stop, so at most one nudge per turn. Never a hard failure.
- SessionEnd can't prompt the agent; it writes open gaps into the ledger for `orient` and `sessions`.
- Does nothing while recording is off.

Build order: prompt text in the ledger plus the printed key; `new --from-prompt`; the tool log and content hash;
the Stop check and `skip`.
