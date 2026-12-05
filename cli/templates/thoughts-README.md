# Thoughts: sequential memory

The project's memory has two parts:

| | **Thoughts** (this directory) | **Engrams** ([`../engrams/`](../engrams/README.md)) |
|---|---|---|
| Kind of memory | Sequential | Episodic |
| Holds | The stream of thinking: inputs, notes, questions, resolutions, links, topology changes, summaries | What was concluded: concepts, decisions, outcomes, implementations, artifacts, notes |
| Organized by | Time (`thoughts/YYYY/MM-DD/`) and the spawn DAG | A core topology (directories) plus typed links |

> **Start here:** run `geniza orient` (a bounded overview), then `geniza` (the full spawn tree, with
> the engrams each thought formed) or `geniza engrams` (the core topology) as needed, or read
> [`INDEX.md`](INDEX.md) and [`../engrams/INDEX.md`](../engrams/INDEX.md).

## Memory is immutable, and nothing in it is final

Every thought and engram is provisional: it may later be elaborated, reduced, or replaced. But nothing is ever
**edited** or **deleted**. Once written, an item is fixed, and change happens only by adding newer items:

| To… | Do this (never edit the file) |
|---|---|
| change an engram | `geniza engram supersede OLD --from INPUT --body -` creates a new version linked `supersedes:OLD` |
| correct a thought | `geniza new … --supersedes OLD` |
| add or remove a relation | `geniza engram link\|unlink …` records a `link` thought |
| change an engram's status | `geniza engram status ID STATUS --parent INPUT` records a `status` thought |
| answer a question | `geniza resolve KEY …` records a `resolution` thought (optionally pointing at an answer engram) |
| update a summary | `geniza refresh` creates a new summary version that supersedes the stale one |

States such as **superseded** and **resolved** are *derived* from these records; they are never written back.
`geniza check` compares memory with git `HEAD`, in both the working tree and the index, and treats any
modified or deleted memory file as an error. The only allowed change to an existing file is relocating or
renaming it (a topology command, or `index` applying the file-name scheme) with its content byte-identical; a
moved file is matched by its `id`.

`geniza check --history` also audits git history: every commit after the baseline commit in
[`.memory-baseline`](../.memory-baseline) that modified a memory file, or deleted one without adding the same
content elsewhere, is an error. This catches what the `HEAD` comparison cannot see once it is committed: commits
made with `--no-verify`, from clones without the hook, and edits inside merges (diffed against the first parent).

**Hooks.** git never copies hooks into a clone, so run `geniza setup` (or `geniza init`) once in each clone (it is safe to rerun).
It links each hook from `.git/hooks` (never `core.hooksPath`, so that any global hooks dispatcher keeps working),
never overwrites a hook that is not this project's, and configures the merge driver below. `check` warns about
anything missing, and `orient` shows it.

- `hooks/pre-commit` runs `geniza check` on every commit.
- `hooks/pre-push` runs `geniza check --history` before every push (run the same in CI).
- `hooks/post-merge` runs `geniza index` after a merge.

**Generated files in merges.** `INDEX.md` files and topic READMEs are committed, so a fresh clone shows them, but
they never conflict: [`.gitattributes`](../.gitattributes) assigns them the `geniza` merge driver, which keeps our
side of `INDEX.md` and of a README's listing, and merges a README's hand-written description three ways. The
post-merge hook then rebuilds them; commit the result. `geniza setup` configures the driver
(`git config merge.geniza.driver 'geniza merge-driver %O %A %B %P'`).

## The spawn DAG

- **An input to an agent is a thought** (kind `input`), whether a human or an AI wrote it. It starts a
  **thinker** (an agent process).
- **A human reply is a child of what it answers.** That can be a thought, or an engram the reply recalls.
- **An AI agent spawning a sub-agent** first records the prompt it sends as an input thought, then passes that
  thought's ID to the sub-agent (for example `THOUGHT_PARENT=<id>`).
- **A thinker's conclusions are formed as engrams** (`formed_from` → the input). Intermediate notes and questions
  worth keeping are thoughts (`note`, `question`).
- **Every act on memory is a thought,** placed under the input that caused it:
  - answering a question records a `resolution` thought;
  - relating engrams records a `link` thought;
  - changing an engram's status (e.g. `decided` → `implemented`, or `abandoned`) records a `status` thought;
  - creating, renaming, or moving a topic, or moving an engram, records a `topology` thought.

  New versions of engrams are engrams themselves, formed from the causing input.
- **Provenance must be acyclic.** Every reference from a newer item to an older one counts toward the DAG:
  `parents`, `formed_from`, `supersedes`, `resolves`, `answer`, `subject`, and `relocates`. `geniza` refuses any
  write that would create a cycle.
- **Reflex activity is never recorded.** Simple commands such as `/commit` are tracked by git and other
  infrastructure.

## Tooling: `geniza`

`geniza` records and queries both kinds of memory.

```sh
# query
geniza orient [--recent N] [--json]              # start here: bounded overview (counts, recent inputs, in flight)
geniza search [TERMS…] [--thoughts|--engrams] [--kind K] [--status S] [--author human|ai|NAME] [--tag T]
                  [--topic PATH] [--rel REL[:ID]] [--under ID] [--since WHEN] [--until WHEN] [--limit N] [--json]
                  [--oldest-first]                   # no terms: newest first, unless --oldest-first
geniza show ID [--body] [--json]                 # any thought or engram: provenance, relations, versions
geniza ancestry ID [--json]                      # provenance chain back to the roots
geniza questions [filters] [--all] [--json]      # open questions (keys: <id>#<hash>; --all adds resolved ones)
geniza resolve KEY --parent INPUT (--answer "…" | --engram ANSWER-ENGRAM)
# summaries (materialized views; sources are never deleted)
geniza summarize --title "…" --view "TERMS/filters" --parent INPUT [--body SYNTHESIS]
geniza summaries [--stale] [--json]
geniza refresh [ID…]                             # new versions of stale summaries (old ones kept)
# view and record
geniza [tree] [ID] [--depth N] [--no-engrams] [--expand-revisions] [--no-revisions] [--json]
geniza new --kind input|note|question --title "…" [--parent ID] [--supersedes ID] --body - < text
geniza engrams [TOPIC] [--links] [--json]        # core topology and its engrams
geniza engram new --kind K --title "…" --topic PATH --from THOUGHT [--link rel:ID]… [--file PATH]… --body -
geniza engram supersede OLD --from INPUT [--title T] [--status S] --body -   # new version
geniza engram show ID                            # same as `geniza show ID`
geniza engram link|unlink ID RELATION TARGET --parent INPUT
geniza engram status ID STATUS --parent INPUT    # decided → implemented, abandoned, …: a status thought
geniza engram move ID… (--topic PATH | --root) --parent INPUT
geniza topic new PATH --description "…" --parent INPUT
geniza topic rename PATH NEW-NAME --parent INPUT
geniza topic move PATH (--under PATH | --root) --parent INPUT
geniza check [--history] [--json]                # validate; suggest topology changes; audit git history
geniza index                                     # regenerate INDEX.md files and topic READMEs
geniza setup                                     # once per clone: install the hooks and the merge driver
```

- **Defaults:** `--parent` and `--from` default to `$THOUGHT_PARENT`, and `--author` defaults to
  `$THOUGHT_AUTHOR` (otherwise the git user). AI agents **must** pass `--author ai:<name>`.
- **Times:** `--since` / `--until` take a date (`2026-12-04`, `2026-12`, `2026`: a period in your local time,
  included whole) or an RFC 3339 timestamp (without an offset: local time), and compare instants, so items
  written in different UTC offsets sort correctly. Stored `created` values are RFC 3339 with an offset.
- **IDs:** any unique fragment of an ID, or an alias such as `T0003`, works wherever an ID is expected.
- **Requirements:** `geniza` on your PATH (`cargo install --git <geniza repository> geniza`). Run `geniza init`
  once per clone: it installs the hooks and the merge driver, and changes nothing that already exists.

## Thought files

- **Location:** `thoughts/YYYY/MM-DD/<HHMMSS>-<short>-<slug>.md`, by creation date and time, so a day's directory
  lists in order. `<short>` is the short ID the tools print. `index` re-files any misplaced or misnamed thought.
- **ID:** a UUIDv7. It needs no coordination between concurrent agents and contains its own timestamp, so sorting
  by ID gives chronological order. Tools show the last 8 hex characters.
- **Front matter** is TOML between `+++` lines, one field per line in a fixed order. Reading is strict: an unknown
  field or value, or a field the item's kind cannot carry, makes the file an error that `check` reports. An empty
  list or absent value is left out, not written empty.

| Field         | Meaning |
|---------------|---------|
| `id`, `aliases` | UUIDv7; other names (e.g. a legacy `T0001`) |
| `title`       | Short summary |
| `kind`        | `input` \| `note` \| `question` \| `resolution` \| `link` \| `status` \| `topology` \| `summary` (\| legacy `revision`) |
| `status`      | `"recorded"`; *superseded* and *resolved* are derived, never written |
| `author`      | The originator: `human:<name>` or `ai:<name>` |
| `agent`       | The specific thinker instance or session |
| `recorded_by` | Optional: who wrote the file, if not the author |
| `created`     | A TOML date-time with a UTC offset, unquoted: `2026-12-04T10:52:45-06:00`. Items are immutable, so only items from before that carry an `updated` |
| `parents`     | What started this thinker, or what this reply answers (thoughts or engrams) |
| `supersedes`  | Older thought(s) this one replaces |
| `resolves`, `answer` | Resolution thoughts: the questions resolved, each `{ item = "<id>", question = "<hash>" }` (no `question` for a question thought), and the engram holding the answer |
| `subject`, `asserts`, `retracts` | Link thoughts: the engram and the relations added or removed, each `{ rel = "<relation>", to = "<engram id>" }` |
| `subject`, `sets` | Status thoughts: the engram and the status it now has (the latest status thought wins) |
| `relocates`   | Topology thoughts that moved engrams |
| `from`, `to`  | Topology thoughts: the topic path before and after (`tooling/cli/`; `/` is the engrams root). A created topic has only `to`, and an engram move has the destination in `to` |
| `summarizes`, `view`, `materialized`, `digest` | Summary thoughts (materialized views) |
| `revises`     | Legacy revision thoughts (before memory became immutable) |
| `tags`        | Lowercase keywords |

## Summaries: materialized views, never lossy

A **summary** (kind `summary`) is a materialized view over thoughts and engrams.

- **What it stores:** a view definition (`view`, the same terms and filters as `search`), the sources it selected
  (`summarizes`), and a digest of their versions.
- **Its body:** an optional hand-written `## Synthesis`, and a generated `## Digest` that `geniza refresh`
  rebuilds when the view goes stale (`geniza summaries` shows which ones are).
- **Source material is never deleted.** Summaries only add to memory. A missing source is a `check` error that
  blocks writes until it is restored.
- **Summaries are immutable too.** `geniza refresh` creates a new version that supersedes the stale one,
  carrying the synthesis forward (or replacing it with `--body`).

Every feature must fit this model:

- refer to items by ID, never by path;
- resolve references through the store;
- put anything that must last into engrams;
- let generated content rebuild from what is present.

## Open questions

Write open questions as bullets under `## Open questions`, or record them as `question` thoughts.
`geniza questions` lists every unresolved one, keyed by a hash of its text (`<item>#<hash>`), so keys
never shift.

**Only thoughts resolve questions.** `geniza resolve <key> --parent <input> --answer "…"` records a
`resolution` thought. When the answer is worth remembering on its own, form it as an engram first and pass
`--engram <id>`. The question's file is never touched. `geniza questions --all` and `geniza show` mark it
`✓ resolved by <thought> · answer <engram>`. A resolution carries over to later versions: when an engram is
superseded, a question whose text is unchanged stays resolved in the new version (edit the text to reopen it).

## Rules for humans and agents

1. **Orient first:** run `geniza orient`; drill down with `geniza tree ID` and `geniza engrams TOPIC`.
2. **Record as you go.** Record inputs verbatim as thoughts. Form conclusions as engrams. Record every change
   with the matching command.
3. **Never edit, never delete.** Replace an engram with `geniza engram supersede`, and a thought with
   `geniza new --supersedes`. To change only an engram's status (including abandoning it), use
   `geniza engram status`; no new version is needed.
4. **Record acts, not edits.** Resolutions, links, status changes, and moves are new thoughts, made through their
   commands.
5. **Never hand-edit generated files or move files by yourself.** Generated files are the `INDEX.md` files and the
   listing part of topic READMEs. Use the topology and engram commands. After changes, run `geniza check`
   and `geniza index`.
6. **Attribute honestly** (`human:` vs `ai:`), and set `agent` so concurrent thinkers can be told apart.
