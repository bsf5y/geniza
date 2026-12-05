# Agent instructions

## Project memory: `thoughts/` and `engrams/`

This project has two kinds of memory, both managed with `bin/recall`:

- **Thoughts** ([`thoughts/`](thoughts/README.md)) are *sequential memory*: the stream of thinking in order,
  stored as dated files. They hold inputs, notes, questions, resolutions, links, topology changes, and
  summaries.
- **Engrams** ([`engrams/`](engrams/README.md)) are *episodic memory*: what was concluded. They hold concepts,
  decisions, outcomes, implementations, artifacts, and notes. Engrams are organized into a core topology of
  topic directories, and typed links add further structure.

What to do:

- **Setup:** `bin/recall` is a symlink to the Rust build in `cli/`. If it fails to run (a fresh clone, or after
  changes to `cli/`), build it: `cargo build --release --manifest-path cli/Cargo.toml` (Rust 1.89 or later).
  Then, once per clone, run `bin/recall setup`: it installs the git hooks and the merge driver, which git never
  copies into a clone. If `orient` reports "setup incomplete", run it before doing anything else.

- **Recording can be switched off** per clone (`bin/recall memory off|on|status`). While it is off, `orient`, every
  `recall` command, and a session hook say so, and commands that record refuse. Then don't record, and don't
  turn it back on yourself: tell the human, who decides.
- **Sessions** (engram `b4506412`): a session is one Claude Code `session_id`. `/clear` and forks start new
  sessions; resume and compaction continue the current one. Items are stamped with it in `agent`, and hooks log
  each session's activity in a per-clone ledger. `bin/recall sessions` lists sessions, and `bin/recall search
  --agent <session>` lists what one recorded. A sub-agent is a sub-thinker of its session, not a new session.
- **Before starting work:** run `bin/recall orient`, a bounded overview (counts, recent inputs, in-flight engrams,
  topics). Drill down only as needed: `bin/recall tree <id> --depth 2`, `bin/recall engrams <topic> --links`.
  To find prior work, use `bin/recall search <terms>` (`--json` for structured output), `bin/recall show <id>`,
  and `bin/recall ancestry <id>`. Check `bin/recall questions` for open questions your work might answer, and
  resolve them with `bin/recall resolve <key> --parent <input id> (--answer "…" | --engram <answer engram>)`.
- **When a human gives you input that starts real work:** record it verbatim as an input thought:
  `bin/recall new --kind input --author human:<name> --recorded-by ai:<model> --title "Input: …" --body - <<'EOF' …`.
  If it replies to an existing thought or engram, make it a child: `--parent <that id>`.
- **When you reach a conclusion, decision, outcome, or artifact:** form an engram from the input:
  `bin/recall engram new --author ai:<model> --kind decision --topic <path> --from <input id> [--link rel:<id>] --body -`.
  Use `bin/recall new --kind note|question` only for intermediate working notes worth keeping.
- **Memory is immutable: never edit or delete a thought or engram file.** To change an engram, create a new
  version: `bin/recall engram supersede <id> --author ai:<model> --from <input id> --body -`. To correct a thought:
  `bin/recall new … --supersedes <id>`. Superseded and resolved states are derived. `bin/recall check` fails
  on any modified or deleted memory file (restore it with `git restore`), and the project's pre-commit hook
  (`bin/hooks/pre-commit`) runs it on every commit. Never bypass it with `--no-verify`.
- **Relating and organizing engrams** is always done through commands, each with `--parent <input id>`:
  - relate: `bin/recall engram link|unlink` (records a `link` thought; the engram is untouched)
  - move: `bin/recall engram move`
  - change the topology: `bin/recall topic new|rename|move`

  Each command records the change as a thought. **Never `mkdir`, `mv`, or rename anything under `thoughts/` or
  `engrams/` by hand.**
- **You decide the topology.** Topics can nest (`topic new a/b/c --parents`). Nest, split, or move things only
  when the content logically calls for it; no structure is prescribed. Treat `bin/recall check` suggestions as
  hints, and record why when you act on one.
- **When spawning a sub-agent:** record the prompt you send as an `input` thought (author `ai:<you>`), then pass
  the sub-agent its ID as `THOUGHT_PARENT=<id>` and its thinker path as `THOUGHT_AGENT=$(bin/recall whoami
  --child <id>)`, along with these instructions.
- **Summaries are materialized views:** `bin/recall summarize --view "…"` condenses a selection without ever
  deleting it. Run `bin/recall refresh` when `bin/recall summaries` shows one is stale; this creates a new
  version that supersedes the old one. **Never delete source material.** Refer to items by ID, and put anything that must last into engrams.
- **Don't record reflex activity:** simple commands such as `/commit` are tracked by git and other infrastructure.
- **Everything is provisional, nothing is mutable.** Never present a thought or engram as final. Replace one
  by superseding it; the old version stays.
- **After changes,** run `bin/recall check` (the provenance DAG and acyclic relations must hold) and
  `bin/recall index`. Never hand-edit `INDEX.md` files or the generated part of topic READMEs.
