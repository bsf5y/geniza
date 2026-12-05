+++
id = "01a2412a-55b2-7376-8da8-729a35f89f1e"
title = "Summaries are materialized views; source material is never deleted"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:07:03-06:00
updated = 2026-12-04T07:07:03-06:00
formed_from = ["01a24127-8a7d-703b-92a1-cace8430988c"]
links = [{ rel = "refines", to = "01a24121-61ac-73a3-9ca7-5e3e9ffeee5a" }, { rel = "depends-on", to = "01a24117-34a6-754c-9e56-06b7ce150f54" }]
tags = ["memory", "summaries", "compaction"]
+++

# Summaries are materialized views; source material is never deleted

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

A summary is a **materialized view**. It is a `summary` thought that stores a view definition (a `recall search`
query), the sources that query selected, and a digest of their versions. It can be refreshed when the sources
change, and it **never deletes or replaces its sources**.

## Details

- **Fields:**
  - `view`: the query, stored with full IDs so it stays unambiguous
  - `summarizes`: the selected sources, as IDs
  - `materialized`: when the view was last computed
  - `digest`: a hash of each source's `id` and `updated`
- **Body:**
  - `## View`: the definition, plus how to refresh it
  - `## Synthesis`: optional prose written by a human or agent. It is preserved across refreshes, but may need a
    `revise` when the view goes stale.
  - `## Digest`: generated. For each source it gives a title link, metadata, a gist (the `## Summary` or the
    verbatim input), and its open questions.
- **Freshness:** a summary is fresh if recomputing the view gives the same digest. It is stale if sources were
  added, dropped, or updated; the reason is reported. It is broken if a source is missing.
- **Never delete:**
  - A missing source is a hard `check` error that blocks every write until the source is restored.
  - `summarizes` is a view reference, not provenance. A refreshed view may cover thoughts newer than the summary,
    and that must not create cycles.
  - Views never include other summaries.
- **Refreshing is reflex activity.** It deterministically recomputes the view, like `index`, so it is not recorded
  as a thought. Creating a summary is recorded: it is a thought under the input that asked for it. Changing the
  synthesis is a revision.
- **The compaction design** (`9ffeee5a`) was revised to match: compaction is now lossless summarization.

## Open questions

- Should a summary's synthesis be flagged in its body (not only by `summaries`) when the view goes stale?
- Should engram topics carry a standing summary that `index` keeps fresh automatically?
