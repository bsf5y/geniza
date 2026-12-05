+++
id = "01a24121-61ac-73a3-9ca7-5e3e9ffeee5a"
title = "Design for future compaction of working memory"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T06:57:16-06:00
updated = 2026-12-04T07:06:45-06:00
formed_from = ["01a2411f-d089-7598-bae7-252cdb8d0776"]
links = [{ rel = "refines", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }, { rel = "relates-to", to = "01a24121-6134-7198-8a19-7f1c6b13ca41" }]
tags = ["memory", "compaction", "design-principle"]
+++

# Design for future compaction of working memory

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

All thoughts are kept. ~~Every design must allow compaction later: old thoughts condensed into `summary` thoughts,
and the originals archived.~~ **Revised by the summaries decision:** compaction is now *summarization without
loss*. Summaries are materialized views over thoughts and engrams, and **source material is never deleted**.

## Details

**Implemented now (forward-compatible hooks):**

- **A thought kind, `summary`.** Its `summarizes` field lists the sources it covers. Only summary thoughts may
  have `summarizes`. ~~`summarizes` edges are part of the provenance DAG.~~ *`summarizes` is a view reference,
  not provenance, because a refreshed view may cover newer thoughts.*
- ~~**Stable references.** The store resolves any summarized ID to its summary, so references stay valid after
  the originals are archived.~~ *This resolution remains only as a read fallback. A missing source is now a
  `check` error that blocks writes until it is restored.*

**Design principles (a checklist for every feature):**

1. **IDs are forever.** Refer to items by ID, never by path, and never by body text assumed to last.
2. **Resolve through the store** (`get`/`need`); never read files by path.
3. **Never delete source material.** Summaries *add* a condensed view. The originals, thoughts and engrams alike,
   stay in place and stay searchable.
4. **Generated files rebuild from what is present** (INDEX files, topic READMEs, summary digests).
5. **Provenance stays a DAG.** Summaries hang under the input that asked for them, and their sources are
   referenced, not re-parented.

## Open questions

- What triggers compaction: age, stream size, or an explicit request?
- At what granularity should thoughts be compacted: by day, by spawn subtree, or by conversation?
- ~~Where do archived originals go: a `thoughts/archive/` tier, git history only, or compressed bundles? Should `recall` search the archive?~~
  **Resolved 2026-12-04:** Nowhere: originals are never deleted or archived. Summaries are materialized views over sources that stay in place.
- Who compacts: a dedicated agent with its own thoughts recorded, or a human-reviewed step?
