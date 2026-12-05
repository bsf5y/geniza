# Engrams: episodic memory

Engrams are durable records of what was concluded: **concepts, decisions, outcomes, implementations, artifacts,
and notes**. Each one is formed from the thoughts that produced it (`formed_from`). The thoughts themselves are
sequential memory, in [`../thoughts/`](../thoughts/README.md), which also documents the CLI.

> **Start here:** `bin/geniza engrams --links`, or [`INDEX.md`](INDEX.md).

## Core topology: the directory tree

- **Topics are directories.** Each topic directory has a `README.md` whose description is hand-written. The tool
  generates the listing below it.
- **The tree is the core.** It is the most resilient way to organize engrams, so it is deliberately a tree: each
  engram lives in exactly one topic directory.
- **Topics can nest to any reasonable depth** (e.g. `a/b/c/`). No particular structure is prescribed: **agents
  decide if and when to nest**, case by case, when that is the logical place for something. Create nested topics
  with `bin/geniza topic new a/b/c --parents --description "…"`; each missing intermediate topic is recorded as its
  own `topology` thought. A small topic is fine when it sits where it logically belongs.
- **It grows organically.** `bin/geniza check` offers hints, not rules. Agents act on them or ignore them, and
  record their reasoning when they act:
  - 3 or more engrams in a topic (or at the root) share a tag that not all of them have → consider nesting them
    in a subtopic named after it
  - more than 12 engrams in a topic → consider subtopics
  - an empty leaf topic → file engrams under it, or move them elsewhere
  - more than 4 levels deep → consider a flatter structure, or relations instead of nesting
- **Every topology change is a thought.** Create, rename, and move topics only with
  `bin/geniza topic new|rename|move`, and move engrams only with `bin/geniza engram move`. Each command records
  the change in sequential memory under the input that caused it. Never `mkdir` or `mv` here by hand.
- **Identity doesn't depend on place.** An engram's ID never changes. Links use IDs, so restructuring never breaks
  them.

## Beyond the core: relations

Engrams link to one another with `links = [{ rel = "<relation>", to = "<engram id>" }, …]`. These links form other topological and
ontological structures that cut across the directory tree. Relations come from a controlled vocabulary:

| Relation      | Inverse (shown on the target) | Structure | Must be acyclic? |
|---------------|-------------------------------|-----------|------------------|
| `part-of`     | `has-part`                    | composition / hierarchy | yes |
| `refines`     | `refined-by`                  | specialization / elaboration | yes |
| `depends-on`  | `required-by`                 | dependency | yes |
| `example-of`  | `has-example`                 | instance / type | yes |
| `supersedes`  | `superseded-by`               | succession (the target is *derived* as superseded) | yes |
| `contradicts` | `contradicts`                 | tension (symmetric) | no |
| `relates-to`  | `relates-to`                  | association (symmetric) | no |

- **Links name a version; tools also show the current one.** A link stays on the exact version it names. When
  that version is superseded, `show` adds the current version (`now …`), the current version lists the link as a
  backlink (noting the earlier version it names), and `search --rel REL:ID` matches either. `supersedes` links
  always mean the literal version.
- **Acyclicity is enforced per relation.** Each relation in the "must be acyclic" column is checked on its own.
  Associative relations may form cycles.
- **Commands:** `bin/geniza engram link|unlink ID RELATION TARGET --parent INPUT` (records a `link` thought).
  `bin/geniza show ID` lists a single engram's links in both directions.
- **Adding a relation type** is a decision. Record it as an engram, then add the type to `RELATIONS` in
  `bin/geniza`.

## Engram files

- **Location:** `engrams/<topic path>/<slug>-<short>.md`, where `<short>` is the short ID the tools print.
  Engrams at the `engrams/` root are unfiled. `index` renames any misnamed engram (its content never changes).
- **Template:** `TEMPLATE.md` shows the usual body sections. `engram new` requires `--body`: an immutable engram
  can never be filled in later, so it is never written with placeholder text.
- **Front matter** is TOML between `+++` lines, read strictly, as for thoughts (see
  [`thoughts/README.md`](../thoughts/README.md)).

| Field         | Meaning |
|---------------|---------|
| `id`, `aliases` | UUIDv7; other names (e.g. a legacy `T0001`) |
| `title`       | Short summary |
| `kind`        | `concept` \| `decision` \| `outcome` \| `implementation` \| `artifact` \| `note` |
| `status`      | `exploring` \| `proposed` \| `decided` \| `accepted` \| `implemented` \| `abandoned` at creation; later changes are `status` thoughts (`bin/geniza engram status`), and *superseded* is derived. `decided` means settled but not yet built (`orient` lists decisions and implementations at `decided` under *To build*); `accepted` means settled with nothing to build (a fact, a definition, a review) |
| `author`, `agent`, `recorded_by` | As for thoughts |
| `created`     | A TOML date-time with a UTC offset. Engrams are immutable, so only engrams from before that carry an `updated` |
| `formed_from` | The thought(s) this engram was formed from (thoughts only) |
| `links`       | `{ rel = "<relation>", to = "<engram id>" }` tables declared at creation; later ones are `link` thoughts |
| `files`       | Artifacts: `{ path = "artifacts/<short>/<name>", sha256 = "…" }` tables (see below) |
| `tags`        | Lowercase keywords |

## Files: artifacts of any type

An engram can carry files: source, images, data, binaries. `bin/geniza engram new --kind artifact --file PATH …`
(repeatable) copies each file to `artifacts/<short>/<name>` (`<short>` is the engram's short ID), records its
path and sha256 in `files`, and adds a `## Files` section linking to the copies. A new version
(`engram supersede`) carries the old version's files over, and `--file` adds more.

Artifacts are memory, so they are immutable: `check` errors if a recorded file is missing or its sha256 differs,
and the immutability checks (`HEAD` and `--history`) cover every file under `artifacts/`. A file there that no
engram records is a warning.

Open questions go under a `## Open questions` heading. `bin/geniza questions --engrams` lists the unresolved
ones (keys `<id>#<hash>`), and `bin/geniza resolve <key> --parent <input> --engram <answer>` resolves one with a
resolution thought. The engram itself is never touched.

**Engrams are immutable.** All engrams are provisional, but none is ever edited. To elaborate, reduce, or
correct one, create a new version with `bin/geniza engram supersede <old> --from <input> --body -`. The new
version keeps the old one's topic, kind, tags, and relations, and adds `supersedes:<old>`. The old version stays,
derived as superseded. Relations added later are `link` thoughts (`bin/geniza engram link`).
