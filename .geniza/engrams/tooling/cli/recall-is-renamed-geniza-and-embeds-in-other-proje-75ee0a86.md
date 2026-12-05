+++
id = "01a2441e-2e36-75ec-815c-ebe875ee0a86"
title = "recall is renamed geniza and embeds in other projects: cargo install, then geniza init creates .geniza/"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:2554a95d-560b-4eaa-b929-57d8f09e7fd0"
created = 2026-12-04T20:52:38-06:00
formed_from = ["01a2438a-3c50-718a-992c-7aa86d998a4d", "01a24408-cc45-762a-8c76-3a8b99b214c7"]
links = [{ rel = "refines", to = "01a243d3-9713-727d-9724-b427d1b1fff1" }, { rel = "relates-to", to = "01a2426f-7b64-76e6-82ef-be20ed4d390e" }]
tags = ["geniza", "embedding", "init"]
+++

# recall is renamed geniza and embeds in other projects: cargo install, then geniza init creates .geniza/

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

The tool is now **geniza** (crate and binary; `bin/geniza` here). Other projects install it
(`cargo install --git <this repo> geniza`) and run `geniza init`, which embeds a store in `<project>/.geniza/` and
sets up the clone. The tool stays in `cli/` in this repository, which keeps its memory at the top level.

## Context

Formed from the request to make this project embeddable as other projects' memory store (6d998a4d) and the
human's answers (99b214c7): name `geniza`, memory in `/.geniza`, install binary + init, keep the tool here, and
have init install hooks, merge driver, agent instructions, and the history baseline.

## Details

- **Discovery:** `$GENIZA_DIR` (or `$MEMORY_DIR`); else the nearest `.geniza/` above the working directory, then
  above the executable; else the nearest directory holding `thoughts/` or `engrams/` (this repo's layout). `.geniza/`
  is searched all the way up first so a host's own `thoughts/` directory is never mistaken for memory. The working
  directory now comes before the executable, as it must for an installed binary.
- **Git checks below the work-tree top:** immutability and `check --history` use `git diff/log --relative` and
  `<rev>:./path`, so paths are relative to the memory root wherever it sits. Tested with an embedded store
  (edit, stage, move, delete, committed edit with `--no-verify`, and the installed pre-commit hook rejecting an edit).
- **`geniza init [DIR] [--no-agents] [--no-claude-hooks]`:** at the git top level, creates only what is missing and
  reports each step: `.geniza/{README.md,.gitignore,.gitattributes,thoughts/README.md,engrams/README.md,
  engrams/TEMPLATE.md,hooks/*}` (templates in `cli/templates/`, compiled in); `.geniza/.memory-baseline` = HEAD
  (skipped with no commits); a `<!-- geniza: begin/end -->` memory section in AGENTS.md, else CLAUDE.md, else a new
  AGENTS.md; `geniza hook <event>` entries merged into `.claude/settings.json`; then `setup` and `index`. It refuses
  a project whose memory is already at the top level.
- **Layout-dependent setup:** an embedded store's hook scripts are `.geniza/hooks/` and its merge driver is
  `geniza merge-driver …` (from PATH); top-level memory keeps `bin/hooks/` and `bin/geniza merge-driver …`.
  `setup` now finds where git runs hooks with `git rev-parse --git-path hooks` (a relative `core.hooksPath` was
  resolved against the memory root before).
- **Renamed per-clone state:** `merge.geniza.driver`, `geniza.recording[OffSince]`, `<git common dir>/geniza/
  sessions.jsonl`, `$GENIZA_SESSION`, `.geniza.lock`. This clone was migrated by hand (config key, ledger moved).
- **Compatibility with immutable memory:** generated markers now say `geniza`; summaries written with the
  `bin/recall refresh` marker are still read (`digest_start` accepts any wording; unit-tested).

## Open questions

- Should this repository move its own memory into `.geniza/`, so it uses the same layout as every host? That means
  relocating immutable files (byte-identical moves pass `check`), which AGENTS.md says is never done by hand.
- What is the canonical install URL for `cargo install --git`? The repository has no remote yet, so templates and
  docs say `<geniza repository>`.
- Should `geniza init` also offer a CI snippet that runs `geniza check --history`?
