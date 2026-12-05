+++
id = "01a24726-4d9b-70f3-8d9d-aeeffa862cd0"
title = "Input: sub-agent prompts for the five architecture specialists and the verifier (paad:agentic-architecture, whole repo)"
kind = "input"
status = "recorded"
author = "ai:claude-fable-5-2"
agent = "claude-code:ecbfe61e-ea1e-4fe8-b821-ddad15a286d0"
created = 2026-12-05T11:00:22-06:00
parents = ["01a24726-2351-729d-8c8b-2e977a0e3be9"]
+++

# Input: sub-agent prompts for the five architecture specialists and the verifier (paad:agentic-architecture, whole repo)

> Provisional: this may be elaborated, reduced, or superseded later.

Six read-only paad:paad-analyst sub-agents are dispatched for a whole-repository architecture review
(tracked files only; untracked files ignored). They record nothing in memory and modify no file.

Shared brief given to every specialist:

- Repo: geniza, a Rust 2024 CLI (cli/, ~9.9k lines in cli/src, ~4.9k lines of tests) that records and queries
  an immutable file-based memory store (.geniza/thoughts, .geniza/engrams), plus git hooks (.geniza/hooks,
  cli/templates/hooks, .githooks/commit-msg), Claude Code hooks (.claude/settings.json), CI
  (.github/workflows/ci.yml), the bin/geniza symlink launcher, and docs (AGENTS.md, README.md,
  CONTRIBUTING.md, cli/README.md).
- Context: an earlier review of cli/ alone ran today (engram 4ab6cd43); since then commits 9b74265 (type the
  domain model), 15e4b50 (TOML front matter) and 907cab3 (drop YAML) landed. Judge the code as it is now.
- Steering-file staleness caveat, refactor-history instruction, and the skill's reporting format (category,
  file:line, label, explanation, evidence, impact, confidence >= 60, read the code, change nothing).

Specialist focuses:

1. Structure & Boundaries: flaws 1, 2, 9, 10, 11, 13, 29; strengths S1, S2, S13, S14.
2. Coupling & Dependencies: flaws 3, 4, 5, 6, 7, 8, 23, 27; strengths S3, S4, S5.
3. Integration & Data: flaws 14-19, 24, 26; strengths S6, S12 (distributed categories Not applicable if not
   distributed; the integrations here are git, the filesystem, hooks, and the Claude Code hook protocol).
4. Error Handling & Observability: flaws 12, 20, 21, 22, 25, 28, 34; strengths S7, S8, S9.
5. Security & Code Quality: flaws 30, 31, 32, 33; strengths S10, S11.

Verifier: receives all specialist findings, re-reads the code at each file:line, drops what it cannot confirm,
validates impact and category, and merges duplicates.
