# Thoughts: working memory

The project's memory has two parts:

| | **Thoughts** (this directory) | **Engrams** ([`../engrams/`](../engrams/README.md)) |
|---|---|---|
| Kind of memory | Working, sequential | Episodic |
| Holds | The stream of thinking: inputs, notes, questions, revisions, topology changes | What was concluded: concepts, decisions, outcomes, implementations, artifacts, notes |
| Organized by | Time (`thoughts/YYYY/MM-DD/`) and the spawn DAG | A core topology (directories) plus typed links |

> **Start here:** run `bin/recall` (the spawn tree, with the engrams each thought formed) and
> `bin/recall engrams` (the core topology), or read [`INDEX.md`](INDEX.md) and
> [`../engrams/INDEX.md`](../engrams/INDEX.md).

## Nothing here is permanent

Every thought and engram is provisional, whoever wrote it and whatever its status. It may later be
**elaborated**, **reduced**, or **superseded**. Nothing is deleted: changes are recorded as thoughts, so the history
of reasoning is itself part of memory.

## The spawn DAG

- **An input to an agent is a thought** (`kind: input`), whether a human or an AI wrote it. It starts a
  **thinker** (an agent process).
- **A human reply is a child of what it answers.** That can be a thought, or an engram the reply recalls.
- **An AI agent spawning a sub-agent** first records the prompt it sends as an input thought, then passes that
  thought's ID to the sub-agent (for example `THOUGHT_PARENT=<id>`).
- **A thinker's conclusions are formed as engrams** (`formed_from` → the input). Intermediate notes and questions
  worth keeping are thoughts (`note`, `question`).
- **Every change to memory is a thought.** Revising, linking, or moving an engram records a `revision` thought.
  Creating, renaming, or moving a topic records a `topology` thought. The new thought is placed under the input
  that caused the change.
- **Provenance must be acyclic.** `parents`, `revises`, and `formed_from` together form a DAG. `bin/recall`
  refuses any write that would create a cycle, and `bin/recall check` catches hand edits.
- **Reflex activity is never recorded.** Simple commands such as `/commit` are tracked by git and other
  infrastructure.

## Tooling: `bin/recall`

`bin/recall` records and queries both kinds of memory.

```sh
# query
bin/recall search [TERMS…] [--thoughts|--engrams] [--kind K] [--status S] [--author human|ai|NAME] [--tag T]
                  [--topic PATH] [--rel REL[:ID]] [--under ID] [--since DATE] [--until DATE] [--limit N] [--json]
bin/recall show ID [--body] [--json]                 # any thought or engram: provenance, relations, revisions
bin/recall ancestry ID                               # provenance chain back to the roots
bin/recall questions [filters] [--json]              # unresolved open questions (keys: <id>:<n> or <id>)
bin/recall resolve KEY --answer "…" [--by ID] --parent INPUT
# summaries (materialized views; sources are never deleted)
bin/recall summarize --title "…" --view "TERMS/filters" --parent INPUT [--body SYNTHESIS]
bin/recall summaries [--stale] [--json]
bin/recall refresh [ID…]                             # re-materialize stale summaries
# view and record
bin/recall [tree] [ID] [--depth N] [--no-engrams] [--expand-revisions] [--no-revisions]
bin/recall new --kind input|note|question --title "…" [--parent ID] --body - < text
bin/recall revise ID… --parent INPUT --title "what changed" --body - < details
bin/recall engrams [TOPIC] [--links]                 # core topology and its engrams
bin/recall engram new --kind K --title "…" --topic PATH --from THOUGHT [--link rel:ID]… --body -
bin/recall engram show ID                            # provenance, relations, backlinks, revisions
bin/recall engram link|unlink ID RELATION TARGET --parent INPUT
bin/recall engram move ID… (--topic PATH | --root) --parent INPUT
bin/recall topic new PATH --description "…" --parent INPUT
bin/recall topic rename PATH NEW-NAME --parent INPUT
bin/recall topic move PATH (--under PATH | --root) --parent INPUT
bin/recall check                                     # validate; suggest topology changes
bin/recall index                                     # regenerate INDEX.md files and topic READMEs
```

- **Defaults:** `--parent` and `--from` default to `$THOUGHT_PARENT`, and `--author` defaults to
  `$THOUGHT_AUTHOR` (otherwise the git user). AI agents **must** pass `--author ai:<name>`.
- **IDs:** any unique fragment of an ID, or an alias such as `T0003`, works wherever an ID is expected.
- **Requirements:** Python 3.14+ (standard library only).

## Thought files

- **Location:** `thoughts/YYYY/MM-DD/<id>-<slug>.md`, by creation date. `index` re-files any misplaced thought.
- **ID:** a UUIDv7. It needs no coordination between concurrent agents and contains its own timestamp, so sorting
  by ID gives chronological order. Tools show the last 8 hex characters.
- **Front matter** (a restricted YAML subset):

| Field         | Meaning |
|---------------|---------|
| `id`, `aliases` | UUIDv7; other names (e.g. a legacy `T0001`) |
| `title`       | Short summary |
| `kind`        | `input` \| `note` \| `question` \| `revision` \| `topology` |
| `status`      | `recorded` (thoughts are records of what happened) |
| `author`      | The originator: `human:<name>` or `ai:<name>` |
| `agent`       | The specific thinker instance or session |
| `recorded_by` | Optional: who wrote the file, if not the author |
| `created`, `updated` | ISO 8601 timestamps |
| `parents`     | What started this thinker, or what this reply answers (thoughts or engrams) |
| `revises`     | Revision thoughts only: the thought(s) or engram(s) changed |
| `tags`        | Lowercase keywords |

## Summaries: materialized views, never lossy

A **summary** (`kind: summary`) is a materialized view over thoughts and engrams.

- **What it stores:** a view definition (`view`, the same terms and filters as `search`), the sources it selected
  (`summarizes`), and a digest of their versions.
- **Its body:** an optional hand-written `## Synthesis`, and a generated `## Digest` that `bin/recall refresh`
  rebuilds when the view goes stale (`bin/recall summaries` shows which ones are).
- **Source material is never deleted.** Summaries only add to memory. A missing source is a `check` error that
  blocks writes until it is restored.
- **Refreshing is reflex activity** and is not recorded. Creating a summary is a thought, and editing its
  synthesis is a revision.

Every feature must fit this model:

- refer to items by ID, never by path;
- resolve references through the store;
- put anything that must last into engrams;
- let generated content rebuild from what is present.

## Open questions

Write open questions as bullets under `## Open questions`, or record them as `question` thoughts.
`bin/recall questions` lists every unresolved one, with a stable key. `bin/recall resolve <key> --answer …`
strikes a bullet through and adds a dated answer, or marks a question thought `resolved`, and records the
revision.

## Rules for humans and agents

1. **Orient first:** run `bin/recall` and `bin/recall engrams`.
2. **Record as you go.** Record inputs verbatim as thoughts. Form conclusions as engrams. Record every change
   with the matching command.
3. **Never delete.** Mark engrams `superseded` or `abandoned`, and link forward with `supersedes`.
4. **Edit in place, then record.** After elaborating or reducing an engram (or a thought), run
   `bin/recall revise <id> --parent <causing input>`. For partial supersession, strike through the replaced
   part and point to its successor.
5. **Never hand-edit generated files or move files by yourself.** Generated files are the `INDEX.md` files and the
   listing part of topic READMEs. Use the topology and engram commands. After changes, run `bin/recall check`
   and `bin/recall index`.
6. **Attribute honestly** (`human:` vs `ai:`), and set `agent` so concurrent thinkers can be told apart.
