+++
id = "01a241f2-e3d4-702b-ac96-98ddf01d333b"
title = "Naming: sequential memory (thoughts) and episodic memory (engrams)"
kind = "decision"
status = "implemented"
author = "ai:claude-fable-5-2"
agent = "claude-code:1b644981-1946-4bee-bf1f-df643be84ffb"
created = 2026-12-04T10:46:06-06:00
formed_from = ["01a241f2-638a-7531-8890-5c23adbda0f5"]
links = [{ rel = "refines", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }]
tags = ["memory", "naming", "conventions"]
+++

# Naming: sequential memory (thoughts) and episodic memory (engrams)

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

The two stores are named, everywhere, **sequential memory** (`thoughts/`) and **episodic memory** (`engrams/`).
"Working memory" is retired as a name for thoughts.

## Context

The human's instruction in `adbda0f5`, answering the review's naming observation (M7 in `REVIEW-2026-12-04.md`):
"working memory" named a permanent, append-only log, and the docs also called it "sequential".

## Details

- Changed in `CLAUDE.md`, the root `README.md`, `thoughts/README.md`, `engrams/README.md`, and `bin/recall`
  (module docstring, CLI description, and the generated `thoughts/INDEX.md` heading).
- Existing thoughts and engrams that say "working memory" are immutable and keep their wording, including the
  title of `ce150f54`, which this engram refines. Read "working memory" in older items as sequential memory.
- New thoughts, engrams, docs, and tool output use only the two names above.
