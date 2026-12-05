+++
id = "01a243fe-b3ef-7710-a875-c549b4506412"
title = "A session is one Claude Code session_id, in segments; child threads are sub-thinkers of it"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:bacf0b11-afd7-41a7-a1ae-24ea6c8717a8"
created = 2026-12-04T20:18:15-06:00
formed_from = ["01a243fe-86a5-71bc-b58d-8e535e203f85"]
links = [{ rel = "refines", to = "01a240e1-8352-72d8-a10f-1fa88650fc9e" }]
tags = ["sessions", "provenance"]
+++

# A session is one Claude Code session_id, in segments; child threads are sub-thinkers of it

> Provisional: this may be elaborated, reduced, or superseded later.

Defines *session* for recall, which the `agent` field has used loosely ("thinker instance or session", `8650fc9e`).
Facts about Claude Code are from its docs (code.claude.com/docs: sessions, hooks, env-vars, sub-agents,
agent-teams, headless), checked 2026-12-04.

## Three levels, outside in

**Session**: one Claude Code `session_id`, the identity of a conversation.
- *Starts:* a fresh `claude` (SessionStart `source: startup`); `/clear` (the old session ends with reason `clear`,
  a new one starts); `/branch` or `--fork-session` (`source: fork`): a new session whose origin is the forked one.
- *Continues* under the same id: `--resume`, `--continue`, `/resume` into it, and compaction (`source: resume` /
  `compact`).
- *Ends:* SessionEnd (`clear`, `resume`, `logout`, `prompt_input_exit`, `other`). An ended session can be resumed.
- Each agent-team teammate and each `claude -p` run is its own session.

**Segment**: one attachment to a session, from a SessionStart to the next start or end, labeled by its `source`.
Time between segments is idle, not a gap.

**Thinker** (the spawn tree, unchanged): work started by an input thought. A session hosts many thinkers; each human
input starts one in the main thread.
- *Child threads (subagents) are sub-thinkers of the session, not sessions.* They share its `session_id`. Their
  identity is the spawn-input thought the parent records (AGENTS.md already requires it).
- The `agent` field is a **path** mirroring the spawn tree:
  `claude-code:<session id>/<spawn short id>[/<nested spawn short id>…]`. The parent passes it to the child as
  `THOUGHT_AGENT`, next to `THOUGHT_PARENT`.
- Claude Code's own subagent `agent_id` appears only in hook JSON, never in the environment, so items can't carry
  it; hooks log it per session (it names the transcript `subagents/agent-<id>.jsonl`).

## Edge cases
- *No session:* a human running `bin/recall` directly, or a tool that sets neither `THOUGHT_AGENT` nor
  `CLAUDE_CODE_SESSION_ID`: `agent` is empty.
- *Inputs* a human gives and an AI records take the recording session as `agent`, so every session's root input
  is stamped with it.
- `$CLAUDE_CODE_SESSION_ID` may hold the startup id after `--continue` (documented caveat); hook stdin
  `session_id` is authoritative.

## Gap
A segment, or part of one, during which recording was off **and** work happened (prompts were submitted). Idle time
is not a gap. Sessions and their events live in a per-clone ledger (not memory); only a gap's summary is recorded,
as a thought, when recording is turned back on.
