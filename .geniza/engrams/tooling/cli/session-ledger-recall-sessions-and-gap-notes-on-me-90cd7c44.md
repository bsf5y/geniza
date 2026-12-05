+++
id = "01a24402-ceed-7163-850e-d7ef90cd7c44"
title = "Session ledger, recall sessions, and gap notes on memory on"
kind = "implementation"
status = "exploring"
author = "ai:claude-opus-5-5"
agent = "claude-code:bacf0b11-afd7-41a7-a1ae-24ea6c8717a8"
created = 2026-12-04T20:22:44-06:00
formed_from = ["01a243fe-86a5-71bc-b58d-8e535e203f85"]
links = [{ rel = "depends-on", to = "01a243fe-b3ef-7710-a875-c549b4506412" }, { rel = "refines", to = "01a243e7-1d9d-755c-8333-aacc9d24c6bc" }]
tags = ["sessions"]
+++

# Session ledger, recall sessions, and gap notes on memory on

> Provisional: this may be elaborated, reduced, or superseded later.

Implements the session definition (`b4506412`) and uses it to make memory gaps visible.

- **Ledger** (`cli/src/ledger.rs`): `<git common dir>/recall/sessions.jsonl`, per clone, append-only, one JSON event
  per line: session-start (source), prompt (time only, never text), session-end (reason), subagent-start/stop
  (agent_id, agent_type), memory-off/memory-on markers; each with whether recording was on. Grouped into sessions
  and segments; a gap is a session's prompts while off.
- **Hooks** (`.claude/settings.json` → hidden `recall hook <event>`, never fails): log the event; print the recording
  canary on SessionStart and UserPromptSubmit; on SessionStart, append `export RECALL_SESSION=<session_id>` to
  `CLAUDE_ENV_FILE` (documented for SessionStart; whether it could override `CLAUDE_CODE_SESSION_ID` is not, so a
  separate variable is used). IDs are checked to be shell-safe first.
- **Stamping** (`commands/common.rs`): `current_session()` = `RECALL_SESSION`, else `CLAUDE_CODE_SESSION_ID`;
  inputs an AI records (`--recorded-by ai:…`) now carry the session. `recall whoami [--child <spawn input>]` prints
  the thinker path; AGENTS.md has spawners pass `THOUGHT_AGENT=$(bin/recall whoami --child <id>)`. `render.rs`
  shows paths as `#<session tail>/<spawn short>…`.
- **Queries:** `recall sessions [--gaps] [--since] [--json]`; `search --agent <fragment>` (also in stored views).
- **Gap notes:** `memory on` records one `note` (tag `gap`) listing the sessions that prompted while off, their
  segments and subagent IDs (to find transcripts). The period is bounded by the last `memory-off` marker in append
  order, not by time: timestamps have one-second resolution, and a time bound double-counted an earlier gap (caught
  by the integration test). The note is built (author checked) before the switch flips; `--no-note` skips it.

Limits: only Claude Code sessions are seen; sessions started before the hooks were installed, or in clones whose
settings lack them, have no ledger entries; subagent Bash can't see Claude's `agent_id`, so items carry the spawn
path instead.
