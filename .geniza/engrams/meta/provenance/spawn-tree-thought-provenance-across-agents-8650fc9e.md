+++
id = "01a240e1-8352-72d8-a10f-1fa88650fc9e"
aliases = ["T0005"]
title = "Spawn tree — thought provenance across agents"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:9efb2654-907f-4966-910b-ec2519e3c091"
created = 2026-12-04T05:47:30-06:00
updated = 2026-12-04T06:46:18-06:00
formed_from = ["01a240e1-018e-7e69-aa51-9220a00c3d73"]
links = [{ rel = "relates-to", to = "01a240d2-3993-7f96-91bb-ad138375e982" }, { rel = "relates-to", to = "01a240d9-e98e-7754-a971-31d7fa42a153" }, { rel = "relates-to", to = "01a240dd-6fe4-78ec-b0b9-552bb2953f21" }]
tags = ["memory", "provenance", "agents", "schema"]
+++

# Spawn tree: thought provenance across agents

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

> **Update (working/episodic split, `ce150f54`):** the spawn tree is now the shape of *working memory*. A thinker's
> conclusions, results, and decisions are formed as **engrams** (`formed_from` → the input), not as child thoughts.
> Thoughts keep inputs, notes, questions, revisions, and topology changes.

### Model

- **Node:** a thought.
- **Thinker:** any agent process, human or AI. A thinker is started by an
  input thought and records zero or more thoughts.
- **Edge:** `parent → child`, meaning *the child was recorded by a thinker that
  the parent thought started*.
- **Roots:** thoughts with no parent: input that doesn't reply to anything in
  the store, such as a human starting new work.
- **Replies:** human input that replies to a thought is a **child of that
  thought**. A conversation therefore forms a chain:
  input → AI result → human reply → AI result → …
- **Siblings:** thoughts with the same parent, in chronological order.
- **Revisions are nodes:** when a thinker changes an existing thought, it
  edits the thought in place *and* records a `kind: revision` node. The node's
  parent is the input that caused the change, and its `revises` field lists
  the thought(s) it changed. A revision therefore shows up in the tree twice:
  as a node under its cause, and as a `✎` marker under each thought it revised.
  Revision nodes replace the per-file `## Revision log` sections.
- **Two DAGs** (`9b96aedb`): thought chains (`parents`, `revises`,
  `supersedes`) and the topology (`topics` between topics) must each be
  acyclic, and every write is checked. Classification edges link the two
  graphs but are in neither cycle check.
- **Three independent views:** a thought's spawn tree (where it came from),
  its topic folder (T0003, what it's about), and its supersedes/related links
  (how the reasoning evolved).

### What to record

| Thought | Record? |
|---------|---------|
| Input text from a human to an agent | **Always.** It is the parent of everything the agent does |
| Conclusions, results, decisions, artifacts | **Always** |
| Questions and intermediate reasoning | Optional. Record them only if they're worth keeping on their own |
| Input text from an AI agent to a sub-agent | **Always** (owner confirmed). Recording the spawn prompt gives the sub-agent a parent ID that exists at the moment it is spawned |
| Reflex activity: simple commands such as `/commit` | **Never.** See *Reflex activity* below |

### Reflex activity

Simple commands, such as `/commit`, are **reflex activity**, not thoughts.
The project's infrastructure records reflex activity: a `/commit` is tracked
by git, for example. The thoughts store records only thinking (inputs that
start thinkers, and the conclusions, results, and artifacts they produce).
The artifacts a reflex produces still live in their own systems (commits,
builds, and so on).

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
| `kind`        | `input` \| `concept` \| `decision` \| `implementation` \| `artifact` \| `question` \| `revision` \| `topic` |
| `topics`      | Classification: the topic(s) of a thought, the first being primary. For a topic, its parent topic(s) |
| `revises`     | Revision nodes only: the thought(s) this revision changed               |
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

- ~~Should AI-to-sub-agent spawn prompts always be recorded?~~ Yes.
- ~~Should trivial commands (e.g. `/commit`) count as input thoughts?~~ No.
  They are reflex activity.
- ~~How do thinkers outside this repo learn their parent ID?~~ Deferred: the
  internal tooling comes first. Future idea: a `thoughts tap` command (see the CLI proposal, T0004).
