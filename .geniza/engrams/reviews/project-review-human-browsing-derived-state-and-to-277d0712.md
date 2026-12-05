+++
id = "01a2414b-346d-735e-8564-fba5277d0712"
title = "Project review: human browsing, derived state, and tool defects"
kind = "outcome"
status = "proposed"
author = "ai:claude-fable-5-2"
agent = "claude-code:1b644981-1946-4bee-bf1f-df643be84ffb"
created = 2026-12-04T07:42:57-06:00
formed_from = ["01a24147-95b6-76a5-bf4b-66662538c308"]
links = [{ rel = "relates-to", to = "01a24136-ddde-72ec-9e3b-799c523ae848" }, { rel = "relates-to", to = "01a24121-6134-7198-8a19-7f1c6b13ca41" }]
tags = ["review", "tooling", "memory"]
+++

# Project review: human browsing, derived state, and tool defects

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

A review of the whole project (model, `bin/recall`, docs) against its stated requirements. The agent-facing query
side works. The human-browsing requirement is the weakest: files do not render well in mdocserve, file names are
indistinguishable, and derived state (superseded, resolved, backlinks) is invisible in the files themselves.
Eleven tool defects were reproduced in a scratch clone. Nothing was changed; these are findings and proposals.

## Context

Formed from the review request `66662538`. Method: read all of `bin/recall` and the READMEs, ran experiments in a
throwaway clone with `MEMORY_DIR`, parsed every front matter block with a real YAML parser, and opened the store
in mdocserve.

## Details

### Requirement: browsable by humans (file explorer, mdocserve)

- mdocserve does not hide front matter. It renders the block as one large heading at the top of every page.
- Six files have front matter that is not valid YAML: `_scalar` leaves `title: Input: …` unquoted.
- File names start with the 36-character UUID, so a sidebar or file explorer shows `01a240d2-3993-7f96-…` for
  every file. The short ID the tools print is the *last* 8 hex characters, which is never visible there.
- Derived state exists only in the CLI and generated indexes. A superseded engram's own page still says
  `status: proposed`, shows no successor, no backlinks, and no resolved marks. References are bare IDs, not links.
- Superseded versions sit beside current ones in the same directory.
- `engrams/meta/README.md` and `engrams/tooling/README.md` each hold two generated sections: the marker text
  changed when the CLI was renamed, so the old listing was frozen into the hand-written description.
- Nothing detects a stale `INDEX.md`; `thoughts/INDEX.md` is one file that grows without bound.

### Requirement: queryable by agents and humans

- `search`, `show`, `questions`, `ancestry` and their `--json` forms work.
- The two orientation commands CLAUDE.md mandates print everything (15 KB and 7 KB after two hours of use).
- `tree`, `engrams`, and `check` have no `--json`. `search` without terms returns the oldest 25 items.

### Defects reproduced

1. `tree --no-engrams` drops every thought below an engram (3 lines shown for 32 thoughts).
2. `topic rename|move|new` change the filesystem before validating; a failed author check leaves the directory
   renamed or created with no topology thought.
3. Summary freshness only tracks source IDs (the digest hashes a field, `updated`, that no longer exists). A
   summary stays "fresh" while its digest still lists a resolved question as open.
4. List values split on commas inside quotes: tag `a,b` reads back as `"a` and `b"`.
5. A question is keyed to one engram version. After `engram supersede`, a resolved question repeated in the new
   body is open again.
6. `engram new` without `--body` writes the template placeholders as a permanent engram.
7. `check` ignores `.md` files with no `id`, duplicate IDs, and missing required fields.
8. Immutability is compared with `HEAD` only. An edit committed with `--no-verify`, or from a clone without the
   hook, is never reported afterwards.
9. `refresh --force` or `--body` without IDs does nothing and says "no stale summaries".
10. `recall <typo>` is treated as a tree ID.
11. Help text for `resolve`, `link`, `unlink`, and `move` still says "records a revision".

### Model design

- Changing only a status (decided → implemented, or abandoning) needs a full new version with the whole body.
- Links point at a specific version; there is no "latest version" resolution, so backlinks split across versions.
- Topics have no identity: rename and move thoughts carry the paths only in their titles.
- No locking, non-atomic multi-file writes, and committed generated files that will conflict between branches.
- The `artifact` kind has no way to hold a non-Markdown file, and the immutability check skips non-`.md` files.
- Every schema change becomes permanent compatibility code, because old data cannot be migrated. Five legacy
  paths already exist (revision thoughts, struck-through questions, `<id>:<n>` keys, `T000x` aliases, `updated`).
- "Working memory" names a permanent, append-only log; the docs also call it "sequential".

### Omissions

- No tests. The root README is one line; setup (Python 3.14, hook install) is only in `thoughts/README.md`.
- Python 3.14 is required only for `uuid.uuid7`, and the pre-commit hook fails outright on older interpreters.
- CLAUDE.md, `thoughts/README.md`, and the INDEX header still describe revisions as a current kind.

### Proposed order of work

1. Make files readable on their own: valid YAML, a file-name scheme people can scan, real links in bodies.
2. Give derived state a rendered home that is checked for freshness, and move superseded versions aside.
3. Fix defects 1–6, validating before any filesystem change.
4. Add a test suite around immutability, the DAG checks, and front matter round-trips.
5. Make status changes an act (a thought), like links.

## Open questions

- Should human-facing derived state live in generated pages, or in a generated region of each file that the immutability check excludes?
- Which file-name scheme: slug first with the short ID as suffix, or the short ID first?
- Should immutability be audited over git history from a baseline commit, not only against `HEAD`?
- Should a question's resolution carry over to later versions of the engram that asks it?
