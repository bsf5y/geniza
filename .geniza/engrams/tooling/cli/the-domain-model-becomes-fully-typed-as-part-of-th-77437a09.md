+++
id = "01a24589-da7b-71ad-83b1-956377437a09"
title = "The domain model becomes fully typed as part of the TOML migration"
kind = "decision"
status = "decided"
author = "ai:claude-opus-5-5"
agent = "claude-code:432daa6d-76c0-421a-ad33-a9de9982fa89"
created = 2026-12-05T03:29:51-06:00
formed_from = ["01a24589-da49-7649-8408-247dc77d1b22"]
links = [{ rel = "refines", to = "01a24294-7577-7777-834c-480eab8da047" }, { rel = "relates-to", to = "01a24588-5359-7670-b75f-49d7dbb577f2" }]
tags = ["rust", "types", "front-matter"]
+++

# The domain model becomes fully typed as part of the TOML migration

> Provisional: this may be elaborated, reduced, or superseded later.

# The domain model becomes fully typed as part of the TOML migration

## Summary

Review finding 8 (ab8da047) is resolved by typing the whole domain model, together with the TOML migration
(dbb577f2):

- **Front matter:** a `serde`-derived struct replaces `Meta(Vec<(String, Val)>)` and its `str`/`list`/`truthy`
  accessors. Kind, status, and relation become enums, IDs become a newtype, and timestamps become typed. Links
  are stored structurally, e.g. `{ rel = "refines", to = "<uuid>" }`, instead of `"rel:<uuid>"` strings.
- **In-memory model:** items are addressed by typed IDs or handles instead of bare `usize` indexes. Relations,
  kinds, and statuses flow through the graph, validation, and rendering code as enums, not strings.

## Rationale

The migration already forces a typed front-matter struct, and it is the only sanctioned moment to change the
stored shape, since memory is otherwise immutable. The human chose to do the in-memory refactor in the same
effort so the model is consistent end to end, instead of leaving it as a separate cleanup.

## Consequences

- Parsing is strict: an unknown kind, status, or relation in a file is a parse error, not a `check` finding.
  This is acceptable with a single store whose files are all migrated in one verified pass.
- The schema is fixed by this migration, so any later change to the stored shape needs another sanctioned
  migration.
- Not implemented yet.
