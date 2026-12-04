---
id: 01a24121-61ac-73a3-9ca7-5e3e9ffeee5a
aliases: []
title: Design for future compaction of working memory
kind: decision
status: decided
author: ai:claude-opus-5-5
agent: claude-code:9efb2654-907f-4966-910b-ec2519e3c091
created: 2026-12-04T06:57:16-06:00
updated: 2026-12-04T06:57:16-06:00
formed_from: [01a2411f-d089-7598-bae7-252cdb8d0776]
links: [refines:01a24117-34a6-754c-9e56-06b7ce150f54, relates-to:01a24121-6134-7198-8a19-7f1c6b13ca41]
tags: [memory, compaction, design-principle]
---

# Design for future compaction of working memory

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

All thoughts are kept for now. Every current and future design must still allow working memory to be **compacted**
later: old thoughts condensed into `summary` thoughts, and the originals archived. The resolution hook for this is
already implemented.

## Details

**Implemented now (forward-compatible hooks):**

- **A reserved thought kind, `summary`.** Its `summarizes` field lists the thoughts it condenses. Only summary
  thoughts may have `summarizes`, and `summarizes` edges are part of the provenance DAG.
- **Stable references.** The store resolves any summarized ID to its summary. `parents`, `revises`, and
  `formed_from` therefore stay valid after the originals are archived. This was tested: with both originals
  deleted, `check` stays clean, and an engram's `formed_from` resolves to the summary.

**Design principles (a checklist for every feature):**

1. **IDs are forever.** Refer to items by ID, never by path, and never by body text assumed to last.
2. **Resolve through the store** (`get`/`need`), so summaries can stand in for archived thoughts.
3. **Engrams are the durable layer and are never compacted.** Anything that must survive goes into an engram.
   Compaction may only condense thoughts.
4. **Generated files rebuild from what is present.** INDEX files and topic READMEs make no assumption that
   every thought still exists.
5. **Provenance stays a DAG.** A summary sits in the provenance graph in place of what it condenses.

## Open questions

- What triggers compaction: age, stream size, or an explicit request?
- At what granularity should thoughts be compacted: by day, by spawn subtree, or by conversation?
- Where do archived originals go: a `thoughts/archive/` tier, git history only, or compressed bundles?
  Should `recall` search the archive?
- Who compacts: a dedicated agent with its own thoughts recorded, or a human-reviewed step?
