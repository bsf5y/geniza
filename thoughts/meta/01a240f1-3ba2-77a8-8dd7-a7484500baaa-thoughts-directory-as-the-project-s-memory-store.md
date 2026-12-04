---
id: T0001
title: Thoughts directory as the project's memory store
status: implemented
kind: decision
tags: [meta, memory, process, conventions]
author: ai:claude-opus-5-5 (from human:wes-cravens prompt)
created: 2026-12-04
updated: 2026-12-04
supersedes: []
superseded_by: []
related: [T0002, T0003]
---

# T0001 — Thoughts directory as the project's memory store

> Provisional: this thought may be elaborated, reduced, or superseded by later thoughts.

## Summary

The project keeps a `thoughts/` directory as its long-lived memory. It records
every concept explored and every detail decided or implemented. Individual
thoughts are never final.

## Context

This came from the project owner's founding request (preserved verbatim in [T0002](T0002-origin-prompt.md)):
create a memory store that tracks the project's concepts and decisions,
organize and index it for quick retrieval by both humans and AI agents, and
treat every thought as open to elaboration, reduction, or replacement.

## Details

What was decided and implemented:

- **Location:** `thoughts/` at the repository root.
- **Entry point:** `thoughts/INDEX.md`, the master index of all thoughts,
  with views by ID, status, and tag.
- **Rules and conventions:** `thoughts/README.md`.
- **Unit of memory:** one Markdown file per concept, named `T####-slug.md`.
  IDs are sequential and never reused.
- **Machine-readable metadata:** YAML front matter (id, title, status, kind,
  tags, author, dates, supersedes/superseded_by, related).
- ~~**Flat structure:** all thoughts sit in one directory and are grouped by tags,
  not folders, so a thought never moves when its classification changes.~~
  *Superseded by [T0003](T0003-emergent-topic-directories.md): topic
  directories emerge over time, and the ID (not the path) is a thought's identity.*
- **Impermanence:** status values are snapshots in time. Thoughts are never
  deleted. When replaced, they are marked `superseded` and linked to their
  successor, which preserves the history of reasoning.
- **Agent discovery:** a root `CLAUDE.md` tells AI agents to consult and
  maintain `thoughts/` as part of their work.

## Open questions

- Should a tool or script eventually generate or validate `INDEX.md` from the
  front matter, instead of maintaining it by hand?
- ~~Will the flat layout still work once there are hundreds of thoughts?~~
  Addressed by T0003.

## Revision log

- 2026-12-04 — ai:claude-opus-5-5 — created from the founding prompt
- 2026-12-04 — ai:claude-opus-5-5 — flat-layout detail superseded by T0003; moved to `meta/`
