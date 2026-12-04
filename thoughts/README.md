# Thoughts — Project Memory Store

This directory is the long-lived memory of the project. It records every
**concept explored** and every **detail decided or implemented**, by humans
or by AI agents, so that any future contributor can quickly recover the
project's reasoning.

> **Start here:** [`INDEX.md`](INDEX.md) lists every thought with its status,
> tags, and lineage. Read it before reading anything else.

## Core principle: nothing here is permanent

The *store* is long-lived; the *thoughts in it* are not final. Every thought
is provisional, whoever wrote it and whatever its status. Any thought may later be:

- **elaborated**: expanded with more detail or reasoning
- **reduced**: narrowed in scope or simplified
- **superseded**: replaced by a newer thought that takes its place

"Decided" and "implemented" describe where a thought stands right now. They
do not mean it can't change. Write thoughts so that a later thought can revise them.

## Layout

```
thoughts/
├── README.md      # this file: purpose, rules, conventions
├── INDEX.md       # master index: the entry point for retrieval
├── TEMPLATE.md    # copy this to create a new thought
├── T####-slug.md  # unclassified thoughts (the root is the inbox)
└── <topic>/       # topic directories that emerge over time
    ├── README.md  # topic description and list of its thoughts
    ├── T####-slug.md
    └── <subtopic>/ …
```

### Emergent topic directories

The directory tree grows as topics emerge, so the store stays easy to browse
with `ls`/`tree`, a file explorer, or an HTML renderer. (Decision: T0003.)

- **The ID is the identity; the path is just placement.** Moving a thought is a
  reclassification, not a new thought.
- New thoughts without a clear topic go in the root (the inbox).
- When **3 or more** thoughts share a primary topic, create a lowercase
  kebab-case directory and `git mv` them into it. Subtopics may nest the same
  way. Aim for a depth of 3 or less.
- When a directory grows past about **12** thoughts, look for subtopics to
  split out. When it drops below **2**, move its thoughts up a level and remove it.
- A thought lives in **one** directory (its primary topic). **Tags** still
  group thoughts across directories in `INDEX.md`.
- Every topic directory has a `README.md` that lists its thoughts.
- After moving a thought, update its path in `INDEX.md` and in both topic
  READMEs, then run `grep -rn "T####-" thoughts/` to fix body links.
  Front-matter references use bare IDs, so they don't need changes.

## Thought files

- **Filename:** `T####-short-kebab-slug.md`. The ID is zero-padded, sequential,
  and never reused (e.g. `T0001-thoughts-memory-store.md`).
- **Front matter:** YAML, so agents can parse it (see `TEMPLATE.md`).
- **One concept per file.** If a thought grows to cover two concepts, split it.

### Front matter fields

| Field           | Meaning                                                        |
|-----------------|----------------------------------------------------------------|
| `id`            | `T####`, unique, never reused                                  |
| `title`         | Short human-readable name                                      |
| `status`        | See status lifecycle below                                     |
| `kind`          | `concept` \| `decision` \| `implementation` \| `question`      |
| `tags`          | Lowercase keywords used for grouping in the index              |
| `author`        | `human:<name>` or `ai:<model/agent>`                           |
| `created`       | ISO date (YYYY-MM-DD)                                          |
| `updated`       | ISO date of last meaningful change                             |
| `supersedes`    | List of thought IDs this one replaces                          |
| `superseded_by` | List of thought IDs that replace this one                      |
| `related`       | List of thought IDs worth reading alongside this one           |

### Status lifecycle

| Status         | Meaning                                                    |
|----------------|------------------------------------------------------------|
| `exploring`    | An idea under consideration; nothing committed             |
| `proposed`     | A concrete suggestion awaiting agreement                   |
| `decided`      | Agreed on for now (still revisable)                        |
| `implemented`  | Reflected in the project's actual artifacts (still revisable) |
| `superseded`   | Replaced by a later thought (see `superseded_by`)          |
| `abandoned`    | Explored and set aside; kept for the record                |

## Rules for humans and agents

1. **Read `INDEX.md` first** when starting work on the project.
2. **Record as you go.** When a concept is explored or a detail is decided or
   implemented, create or update a thought in the same change.
3. **Never delete a thought.** Mark it `superseded` or `abandoned` and link
   forward. The history of reasoning is part of the memory.
4. **Superseding:** create the new thought with `supersedes: [T####]`. Set the
   old thought's `status: superseded` and `superseded_by: [T####]`. Add a
   one-line note at the top of the old thought's body pointing to the new one.
5. **Elaborating or reducing:** edit the thought in place, bump `updated`, and
   add an entry to its `## Revision log`.
6. **Keep `INDEX.md` and topic READMEs in sync** on every create, status
   change, retitle, or move.
7. **Partial supersession:** when a new thought replaces only part of an
   older one, strike through that part in the old thought, point it to the
   new thought, and log the revision. The old thought keeps its status.
8. **Attribute authorship** honestly (`human:` vs `ai:`).
