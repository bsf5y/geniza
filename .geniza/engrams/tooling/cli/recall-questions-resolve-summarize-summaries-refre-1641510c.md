+++
id = "01a2412a-562d-73ad-94f9-6f661641510c"
title = "recall: questions, resolve, summarize, summaries, refresh"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T07:07:03-06:00
updated = 2026-12-04T07:07:03-06:00
formed_from = ["01a24127-8a7d-703b-92a1-cace8430988c"]
links = [{ rel = "refines", to = "01a24121-6134-7198-8a19-7f1c6b13ca41" }, { rel = "depends-on", to = "01a2412a-55b2-7376-8da8-729a35f89f1e" }]
tags = ["recall", "questions", "summaries"]
+++

# recall: questions, resolve, summarize, summaries, refresh

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

New `recall` commands list and resolve open questions across both realms, and create and maintain summaries
(materialized views).

## Details

- **`questions [filters] [--json]`** lists unresolved questions. Sources:
  - bullets under `## Open questions` that aren't struck through
  - `question` thoughts that aren't `resolved`

  Keys are `<id>:<n>` for a bullet, numbered over *all* bullets so that keys stay stable after resolving, and
  `<id>` for a question thought. It takes the same filters as `search`, and skips superseded or abandoned items
  unless `--status` is given.
- **`resolve KEY --answer A [--by ID] --parent IN`:**
  - for a bullet, strikes it through and appends `**Resolved <date>:** answer`
  - for a question thought, sets `status: resolved` and adds a `## Resolution` section

  Either way it records a revision thought with Q and A.
- **`summarize --title T --view "…" --parent IN [--body synthesis]`**, **`summaries [--stale] [--json]`**, and
  **`refresh [ID…] [--force]`**: see the summaries decision.
- **Shared selection layer.** `search`, `questions`, and summary views all go through `select()`, which takes the
  same terms and filters plus a new `--id`.
- `show` displays a summary's view and freshness. `check` warns on stale summaries and errors on missing sources.
  `thoughts/INDEX.md` lists summaries and the open questions in thoughts. `engrams/INDEX.md` lists open questions
  with their keys.
- Tested in a temporary store: the summary lifecycle (fresh → stale → refresh, synthesis preserved), a deleted
  source (refused), question keys staying stable across resolves, and both kinds of resolve.
