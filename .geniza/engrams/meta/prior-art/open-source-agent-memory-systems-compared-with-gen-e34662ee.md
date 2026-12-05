---
id: 01a24422-6243-73c9-a352-a445e34662ee
aliases: []
title: Open-source agent memory systems compared with geniza
kind: concept
status: exploring
author: ai:claude-opus-5-5
agent: claude-code:0fbe19de-544e-4bc4-8a20-5dcd9e2b0366
created: 2026-12-04T20:57:13-06:00
formed_from: [01a24422-219b-7258-8dc9-50ddf2ea1c8e]
links: []
tags: []
---

# Open-source agent memory systems compared with geniza

> Provisional: this may be elaborated, reduced, or superseded later.

# Open-source agent memory systems compared with geniza

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Surveyed as of 2026-12. geniza stands apart in four ways: memory is never edited or deleted, the human's inputs are kept verbatim, every conclusion traces back to them, and no model is needed to write memory. Other systems are ahead on search by meaning, automatic capture, "true when" vs. "recorded when" dates, fact-sized records, and MCP access.

## Context

The human asked for a survey of open-source agent memory systems and a comparison with ours (input f2ea1c8e).
Sources are mostly third-party comparisons and vendor docs (Atlan, Cognee, Vectorize, Zep/Graphiti docs,
Thoughtworks Radar, project READMEs); details are approximate and were not verified against source code.

## Details

### A. Memory services and libraries (database-backed, a model extracts facts)

| System | Store | How memory is formed | Change model | Provenance |
|---|---|---|---|---|
| Mem0 | vector DB (+ optional graph) | a model extracts facts and decides ADD/UPDATE/DELETE/NOOP | mutable; history log | weak (fact → message) |
| Letta (MemGPT) | Postgres: core blocks, archival, recall | the agent edits its own memory blocks via tools; sleep-time agents consolidate | mutable blocks | conversation log only |
| Zep / Graphiti | temporal knowledge graph | a model extracts entities and edges from "episodes" | bi-temporal; contradicted edges are invalidated, not deleted | edges → source episodes |
| Cognee | graph + vector | pipeline; `memify` prunes and reweights | mutable, self-pruning | partial |
| LangMem | LangGraph store | semantic, episodic, and procedural extraction; prompt optimization | mutable | minimal |
| A-MEM | vector + Zettelkasten notes | new notes trigger "memory evolution" that rewrites old ones | mutable by design | links between notes |

### B. File- and git-based memory for coding agents (closest relatives)

| System | Store | Shape | Notes |
|---|---|---|---|
| Basic Memory | Markdown files, SQLite index | entities with `- [category] obs` and `rel [[Link]]`; MCP server | files edited in place; two-way sync |
| Beads (`bd`) | SQLite/Dolt → JSONL in git | dependency graph of work items; hash IDs merge cleanly | task memory, not knowledge; mutable status |
| claude-mem | SQLite + Chroma, local | Claude Code hooks capture tool use; model summaries injected at SessionStart | automatic, uncurated, not in git |
| Claude Code CLAUDE.md / auto-memory | Markdown | flat instructions and notes | editable, no structure |
| ai-memory, agent-memory, Krimto, DiffMem | Markdown in git | wiki or fact files; DiffMem uses git diffs as its time axis | mostly editable files |

### Where geniza stands apart

1. **Nothing is edited or deleted; changes are superseded, and this is enforced** (`check`, pre-commit, pre-push history audit). Graphiti comes closest (it invalidates rather than deletes), but only for edges.
2. **Inputs are kept verbatim, and every engram traces back to them** (`--from`, `ancestry`). Others keep at most a back-pointer from an extracted fact.
3. **Two kinds of memory:** sequential thoughts and episodic engrams, roughly Letta's recall and archival, but curated by the agent rather than automatic.
4. **Agents organise the topics, and every reorganisation is recorded.** No other system records changes to memory's own structure.
5. **Questions are first-class records** that get resolved; Beads tracks work items, nobody tracks questions.
6. **Summaries are views that can go stale and be refreshed;** they never replace their source (Letta and claude-mem compress or replace).
7. **Built for git:** merge driver, hooks, sessions ledger, sub-agent thinker paths. Beads is the only peer as merge-aware.
8. **No model in the core:** judgement belongs to the agent. Every system in group A needs a model to write memory.

### Where others are ahead (candidate gaps)

1. Search by meaning (vector or hybrid): Mem0, Cognee, claude-mem. geniza's `search` matches words only.
2. Automatic capture: claude-mem and Letta record without the agent deciding to.
3. "True when" vs. "recorded when" (Graphiti); geniza has only record time and supersession.
4. Fact- and entity-sized records (Graphiti, Basic Memory, Mem0); engrams are document-sized.
5. MCP server (Basic Memory, Cognee, agent-memory); geniza is a command-line tool only.
6. Forgetting, decay, and reweighting (Cognee, Mem0). Left out of geniza on purpose.
7. Memories loaded automatically at session start (claude-mem); geniza's `orient` must be run.
8. Scoping by user, team, or organisation (Mem0, Krimto); geniza has one store per repository and `--author`.

## Open questions

- Which of the gaps, if any, should geniza adopt without weakening immutability or the model-free core?
