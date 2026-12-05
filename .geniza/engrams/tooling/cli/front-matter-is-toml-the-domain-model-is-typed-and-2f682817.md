+++
id = "01a246d7-581e-71c6-8c0d-38452f682817"
title = "Front matter is TOML, the domain model is typed, and accepted marks settled engrams with nothing to build"
kind = "implementation"
status = "implemented"
author = "ai:claude-fable-5-2"
agent = "claude-code:4c809b88-cba3-40e6-b9a9-177ba55e891e"
created = 2026-12-05T09:34:07-06:00
formed_from = ["01a246ae-b6a4-7016-b934-e322ebbc7947"]
links = [{ rel = "refines", to = "01a24588-5359-7670-b75f-49d7dbb577f2" }, { rel = "refines", to = "01a24589-da7b-71ad-83b1-956377437a09" }, { rel = "refines", to = "01a245b6-bfee-7599-abac-76f675d1ba07" }]
tags = ["toml", "front-matter", "rust", "status"]
+++

# Front matter is TOML, the domain model is typed, and accepted marks settled engrams with nothing to build

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Every memory file has TOML front matter between `+++` lines, read strictly by `serde` and the `toml` crate into a typed
item. YAML support is gone. The `accepted` status exists, and the premise (`1f79dfae`) and the two reviews
(`ab8da047`, `277d0712`) use it. This builds decisions `dbb577f2` and `77437a09` and finishes step 3 of `75d1ba07`.

## Context

Formed from the request to execute the plan in `typing-the-domain-model-plan.md`. Commits on branch
`typing-the-domain-model-plan`: `9b74265` (typed model), `15e4b50` (TOML writer and the one-off migration command),
`e437f24` (the migration), `907cab3` (YAML removed, baseline moved), `9c17402` (docs).

## Details

**On-disk schema.** One `key = value` line per field, in a fixed order; an empty list or absent value is left out.

- `created`, `updated`, `materialized`: TOML date-times with an offset, not strings.
- `links`, `asserts`, `retracts`: `{ rel = "refines", to = "<id>" }`.
- `resolves`: `{ item = "<id>", question = "<hash>" }` (no `question` for a question thought).
- `files`: `{ path = "…", sha256 = "…" }`.
- Kept from before immutability: `updated` (it differs from `created` on some early files), and one engram
  (`5c4f6cda`) that stores `status = "superseded"`. That value is read but cannot be set.
- A thought still writes `status = "recorded"`.

**Code.** `cli/src/model.rs` holds the types: `Id` (a UUIDv7), `Stamp`, `Author`, enums for kind, status and
relation, `Link`, `QuestionRef`, `FileRef`, and `Item`, whose thought variant carries an `Act` with only the
fields that kind may have. `cli/src/frontmatter.rs` is the wire format: a flat `serde` struct that rejects unknown
fields, converted to an `Item`, and a writer. `Store` hands out `Handle`s that stay valid when items are added,
in place of indexes into a vector that was re-sorted.

**Stricter than before.**

- An unknown field, kind, status or relation, a field on the wrong kind, a malformed ID or timestamp, or a
  reference that is not a full ID makes the file a hard error that names it. Unknown kinds used to be warnings.
- `--kind`, `--status` and the relation argument reject unknown values as usage errors (exit 2).
- Control characters in every text value read from a file, and in parse errors that quote one, are neutralized.

**The migration.** `geniza migrate-toml` existed for two commits. It converted 172 thoughts and 76 engrams. Each
file was parsed from YAML into an `Item`, written as TOML, parsed again and compared for equality, along with
the body and the text of each timestamp; nothing was written until all passed. While the command existed,
`check` accepted an edited memory file only if it was byte for byte that conversion. Afterwards
`search --json` over the whole store was identical record for record, and `engrams/INDEX.md` and every topic
README were byte-identical.

- The migration is recorded by its commit and the history baseline. No thought marks the items as revised.
- `.geniza/.memory-baseline` now names the migration commit `e437f24`, so `check --history` audits every commit
  after it. This follows the D1 migration (`c86270a`), not the two revision thoughts the decision cited: those
  landed before memory was immutable.

**The `accepted` status.** `decided` means settled and still to build; `accepted` means settled with nothing to
build. `orient`'s *To build* view is unchanged. `check` suggests `accepted` for a concept or outcome left at
`decided`.

## Open questions

- Should review `4ab6cd43` (an outcome at `decided`, recorded by another session during this work) move to `accepted` too?
