---
id: T0005
title: Spawn tree — thought provenance across agents
status: decided
kind: decision
tags: [memory, provenance, agents, schema]
author: human:wes-cravens
recorded_by: ai:claude-opus-5-5
created: 2026-12-04
updated: 2026-12-04
parent:
supersedes: []          # once migration runs, partially supersedes T0001 (sequential IDs) and the README's filename rule
superseded_by: []
related: [T0001, T0003, T0004]
---

# T0005 — Spawn tree: thought provenance across agents

> Provisional: this thought may be elaborated, reduced, or superseded by later thoughts.

## Summary

Thoughts form a **tree of where they came from**. The input text given to an
agent is a thought. The agent process it starts is a new **thinker**. Any
conclusion, result, or artifact that thinker produces is a **child** thought
of that input. Thinkers can spawn further thinkers, so the tree can be
arbitrarily deep. Example: Thought A (input) → Agent B thinks → Thought B (result).

## Context

The project owner clarified what "hierarchically structured" means for the
thoughts CLI (T0004). Then, on 2026-12-04, they answered this thought's open questions:

1. Human input to an agent **counts as a thought**, and the agent process it
   starts is a new thinker. Questions the agent generates may not be worth
   keeping. Conclusions, results, and artifacts definitely are.
2. Multiple parents: no scenario is known yet, but it can't be ruled out.
3. ID format: whatever is **machine-friendly and resilient**. The choice was
   delegated to the AI.

## Details

### Model

- **Node:** a thought.
- **Thinker:** any agent process, human or AI. A thinker is started by an
  input thought and records zero or more thoughts.
- **Edge:** `parent → child`, meaning *the child was recorded by a thinker that
  the parent thought started*.
- **Roots:** thoughts with no parent. Typically these are a human's input that
  is not a response to anything in the store.
- **Siblings:** thoughts with the same parent, in chronological order.
- **Three independent views:** a thought's spawn tree (where it came from),
  its topic folder (T0003, what it's about), and its supersedes/related links
  (how the reasoning evolved).

### What to record

| Thought | Record? |
|---------|---------|
| Input text from a human to an agent | **Always.** It is the parent of everything the agent does |
| Conclusions, results, decisions, artifacts | **Always** |
| Questions and intermediate reasoning | Optional. Record them only if they're worth keeping on their own |
| Input text from an AI agent to a sub-agent | **Proposed: always.** This extends rule 1 to AI-to-AI spawning. Recording the spawn prompt gives the sub-agent a parent ID that exists at the moment it is spawned |

### ID format: UUIDv7 (decided)

- `id` is a **UUIDv7** (RFC 9562), written in lowercase canonical form, e.g.
  `019ae8c4-7b2e-7c3a-9f41-3d5e8a1b2c6f`.
- **Machine-friendly:** it's an IETF standard, can be stored as a native UUID
  type in databases, and has library support in every major language. Python
  3.14 generates it with `uuid.uuid7()`.
- **Resilient:** it has 74 random bits, so concurrent agents need no shared counter or
  lock. It also contains a millisecond timestamp, so sorting by ID gives
  chronological order even if other metadata is lost.
- **Filename:** `<id>-<slug>.md`. Listing a folder with `ls` or a file
  explorer therefore shows thoughts in chronological order.
- **Short form for humans:** tools show the last 8 hex characters, which are
  random and so rarely collide (the leading characters are the timestamp and
  collide often). Tools accept any unique fragment of an ID.
- **Legacy IDs:** existing thoughts get a UUIDv7 during migration, and their
  `T####` ID is kept in `aliases` so old references still resolve.

### Front matter (decided)

| Field         | Meaning                                                                 |
|---------------|-------------------------------------------------------------------------|
| `id`          | UUIDv7                                                                  |
| `aliases`     | Other IDs for this thought (e.g. legacy `T0001`)                        |
| `parents`     | **List** of parent thought IDs. Usually 0 or 1 entries; see below       |
| `kind`        | `input` \| `concept` \| `decision` \| `implementation` \| `artifact` \| `question` |
| `author`      | The originator only: `human:<name>` or `ai:<name>`                      |
| `agent`       | ID of this specific thinker (agent instance or session), so concurrent thinkers with the same name can be told apart |
| `recorded_by` | Optional: who wrote the file, if not the author                         |
| `created`     | ISO 8601 timestamp with timezone                                        |
| *(unchanged)* | `title`, `status`, `tags`, `updated`, `supersedes`, `superseded_by`, `related` |

**Multiple parents:** `parents` is a list, so the schema handles the case
without any future migration. Tools draw the tree from the **first** parent
and show any others as cross-references (`↳ also from …`). This keeps the
tree view clean until a real multi-parent case turns up.

### Rules that change for concurrent writers

1. **Sequential `T####` IDs end** at migration and are replaced by UUIDv7
   (this partially supersedes T0001).
2. **`INDEX.md` and topic READMEs become generated files** (`thoughts index`,
   T0004). Agents write only their own thought files, so they never conflict
   with one another.

### Migration plan (not yet run)

1. Assign each existing thought a UUIDv7. Use its original creation time if
   known; otherwise keep the current order. Keep its `T####` in `aliases`.
2. Rename each file to `<id>-<slug>.md` with `git mv`.
3. Backfill this session's human inputs as `kind: input` thoughts, and
   re-parent the AI's results under them:

   ```
   input: founding prompt (human)            ← currently embedded in T0002
   ├── T0002 origin & premise (ai result)
   └── T0001 memory store design (ai result)
   input: "topic directories would be better for humans" (human)
   └── T0003 emergent topic directories (ai result)
   input: "propose a CLI…" (human)
   └── T0004 thoughts CLI (ai result)
   input: "the tree is agent A → agent B…" (human)
   └── T0005 spawn tree (ai result)
   input: answers to T0005's questions (human)
   └── (updates to T0004/T0005, plus migration commits)
   ```

   Once their inputs are separate thoughts, T0001–T0005 change from
   `author: human:…` to `author: ai:claude-opus-5-5`, because the AI wrote
   them and the human input becomes its own thought.
4. Regenerate `INDEX.md`, and update the store README's conventions to match.

## Open questions

- Should AI-to-sub-agent spawn prompts always be recorded, as proposed above?
- How do thinkers that don't run in this repo learn their parent ID?
  (Possibly an environment variable such as `THOUGHT_PARENT`, set by whatever spawns them.)
- Should trivial commands (e.g. `/commit`) count as input thoughts? Their
  results (commits) are already recorded in git.

## Revision log

- 2026-12-04 — ai:claude-opus-5-5 — created from the project owner's clarification of the T0004 tree
- 2026-12-04 — ai:claude-opus-5-5 — status set to decided based on the owner's answers. Input text is a thought
  and an agent process is a thinker. `parent` became the list `parents`. UUIDv7 chosen as the ID format. Added
  what-to-record guidance and the migration plan.
