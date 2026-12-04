# Agent instructions

## Project memory: `thoughts/` and `engrams/`

This project has two kinds of memory, both managed with `bin/recall`:

- **Thoughts** ([`thoughts/`](thoughts/README.md)) are *working memory*: the sequential stream of thinking,
  stored as dated files. They hold inputs, notes, questions, revisions, and topology changes.
- **Engrams** ([`engrams/`](engrams/README.md)) are *episodic memory*: what was concluded. They hold concepts,
  decisions, outcomes, implementations, artifacts, and notes. Engrams are organized into a core topology of
  topic directories, and typed links add further structure.

What to do:

- **Before starting work:** run `bin/recall` (the spawn tree) and `bin/recall engrams --links` (the topology).
  To find prior work, use `bin/recall search <terms>` (`--json` for structured output), `bin/recall show <id>`,
  and `bin/recall ancestry <id>`. Check `bin/recall questions` for open questions your work might answer, and
  resolve them with `bin/recall resolve <key> --answer … --parent <input id>`.
- **When a human gives you input that starts real work:** record it verbatim as an input thought:
  `bin/recall new --kind input --author human:<name> --recorded-by ai:<model> --title "Input: …" --body - <<'EOF' …`.
  If it replies to an existing thought or engram, make it a child: `--parent <that id>`.
- **When you reach a conclusion, decision, outcome, or artifact:** form an engram from the input:
  `bin/recall engram new --author ai:<model> --kind decision --topic <path> --from <input id> [--link rel:<id>] --body -`.
  Use `bin/recall new --kind note|question` only for intermediate working notes worth keeping.
- **When you change an existing engram (or thought):** edit it in place, then record the change:
  `bin/recall revise <id>… --author ai:<model> --parent <input id> --title "…"`.
- **Relating and organizing engrams** is always done through commands, each with `--parent <input id>`:
  - relate: `bin/recall engram link|unlink`
  - move: `bin/recall engram move`
  - change the topology: `bin/recall topic new|rename|move`

  Each command records the change as a thought. **Never `mkdir`, `mv`, or rename anything under `thoughts/` or
  `engrams/` by hand.** Act on `bin/recall check` suggestions when they make sense.
- **When spawning a sub-agent:** record the prompt you send as an `input` thought (author `ai:<you>`), then pass
  its ID to the sub-agent, for example `THOUGHT_PARENT=<id>`, along with these instructions.
- **Summaries are materialized views:** `bin/recall summarize --view "…"` condenses a selection without ever
  deleting it. Run `bin/recall refresh` when `bin/recall summaries` shows one is stale. **Never delete source
  material.** Refer to items by ID, and put anything that must last into engrams.
- **Don't record reflex activity:** simple commands such as `/commit` are tracked by git and other infrastructure.
- **Everything is provisional.** Never present a thought or engram as permanent, and never delete one. Supersede
  an engram with a new one (`--link supersedes:<old>`) and mark the old one `superseded`.
- **After changes,** run `bin/recall check` (the provenance DAG and acyclic relations must hold) and
  `bin/recall index`. Never hand-edit `INDEX.md` files or the generated part of topic READMEs.
