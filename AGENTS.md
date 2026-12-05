# Agent instructions

## Project memory: `.geniza/`

This project has two kinds of memory, both managed with `bin/geniza`:

- **Thoughts** ([`.geniza/thoughts/`](.geniza/thoughts/README.md)) are *sequential memory*: the stream of thinking in order,
  stored as dated files. They hold inputs, notes, questions, resolutions, links, topology changes, and
  summaries.
- **Engrams** ([`.geniza/engrams/`](.geniza/engrams/README.md)) are *episodic memory*: what was concluded. They hold concepts,
  decisions, outcomes, implementations, artifacts, and notes. Engrams are organized into a core topology of
  topic directories, and typed links add further structure.

What to do:

- **Setup:** `bin/geniza` is a symlink to the Rust build in `cli/`. If it fails to run (a fresh clone, or after
  changes to `cli/`), build it: `cargo build --release --manifest-path cli/Cargo.toml` (Rust 1.89 or later).
  Then, once per clone, run `bin/geniza setup`: it installs the git hooks and the merge driver, which git never
  copies into a clone. If `orient` reports "setup incomplete", run it before doing anything else.

- **Recording can be switched off** per clone (`bin/geniza memory off|on|status`). While it is off, `orient`, every
  `geniza` command, and a session hook say so, and commands that record refuse. Then don't record, and don't
  turn it back on yourself: tell the human, who decides.
- **Sessions** (engram `b4506412`): a session is one Claude Code `session_id`. `/clear` and forks start new
  sessions; resume and compaction continue the current one. Items are stamped with it in `agent`, and hooks log
  each session's activity in a per-clone ledger. `bin/geniza sessions` lists sessions, and `bin/geniza search
  --agent <session>` lists what one recorded. A sub-agent is a sub-thinker of its session, not a new session.
- **Before starting work:** run `bin/geniza orient`, a bounded overview (counts, recent inputs, engrams to build and in flight,
  topics). In Claude Code the SessionStart hook already puts it in your context; run it again only to refresh it
  or if it is missing. Drill down only as needed: `bin/geniza tree <id> --depth 2`, `bin/geniza engrams <topic> --links`.
  To find prior work, use `bin/geniza search <terms>` (`--json` for structured output), `bin/geniza show <id>`,
  and `bin/geniza ancestry <id>`. Check `bin/geniza questions` for open questions your work might answer, and
  resolve them with `bin/geniza resolve <key> --parent <input id> (--answer "…" | --engram <answer engram>)`.
- **When a human gives you input that starts real work:** record it verbatim as an input thought:
  `bin/geniza new --kind input --author human:<name> --recorded-by ai:<model> --title "Input: …" --body - <<'EOF' …`.
  If it replies to an existing thought or engram, make it a child: `--parent <that id>`.
- **Prompt keys** (capture, decision `43327688`): while recording is on, the prompt hook prints a key for each
  prompt (`this prompt is p-3f2a9c`). To record that prompt as an input, prefer `bin/geniza new --from-prompt <key>
  --author human:<name> --recorded-by ai:<model> --title "Input: …"`: it copies the logged text word for word.
  If a turn changes files with nothing recorded, the Stop hook asks once: record the input (and any engram), or,
  when there is nothing worth keeping, `bin/geniza skip <key> --reason "…"`. `bin/geniza sessions --unrecorded` lists the
  prompts still open.
- **When you reach a conclusion, decision, outcome, or artifact:** form an engram from the input:
  `bin/geniza engram new --author ai:<model> --kind decision --topic <path> --from <input id> [--link rel:<id>] --body -`.
  Use `bin/geniza new --kind note|question` only for intermediate working notes worth keeping.
- **Decisions that still need building** (engram `75d1ba07`): every one becomes a `decision` or `implementation`
  engram with status `decided`, never only a resolution answer (resolve with `--engram <id>`). `orient` lists
  these under *To build*. When it is built, run `bin/geniza engram status <id> implemented --parent <input id>`.
  A settled engram with nothing to build (a fact, a definition, a review) gets `accepted`, not `decided`.
- **Memory is immutable: never edit or delete a thought or engram file.** To change an engram, create a new
  version: `bin/geniza engram supersede <id> --author ai:<model> --from <input id> --body -`. To correct a thought:
  `bin/geniza new … --supersedes <id>`. Superseded and resolved states are derived. `bin/geniza check` fails
  on any modified or deleted memory file (restore it with `git restore`), and the project's pre-commit hook
  (`.geniza/hooks/pre-commit`) runs it on every commit. Never bypass it with `--no-verify`.
- **Relating and organizing engrams** is always done through commands, each with `--parent <input id>`:
  - relate: `bin/geniza engram link|unlink` (records a `link` thought; the engram is untouched)
  - move: `bin/geniza engram move`
  - change the topology: `bin/geniza topic new|rename|move`

  Each command records the change as a thought. **Never `mkdir`, `mv`, or rename anything under `.geniza/thoughts/` or
  `.geniza/engrams/` by hand.**
- **You decide the topology.** Topics can nest (`topic new a/b/c --parents`). Nest, split, or move things only
  when the content logically calls for it; no structure is prescribed. Treat `bin/geniza check` suggestions as
  hints, and record why when you act on one.
- **When spawning a sub-agent:** record the prompt you send as an `input` thought (author `ai:<you>`), then pass
  the sub-agent its ID as `THOUGHT_PARENT=<id>` and its thinker path as `THOUGHT_AGENT=$(bin/geniza whoami
  --child <id>)`, along with these instructions.
- **Summaries are materialized views:** `bin/geniza summarize --view "…"` condenses a selection without ever
  deleting it. Run `bin/geniza refresh` when `bin/geniza summaries` shows one is stale; this creates a new
  version that supersedes the old one. **Never delete source material.** Refer to items by ID, and put anything that must last into engrams.
- **Don't record reflex activity:** simple commands such as `/commit` are tracked by git and other infrastructure.
- **Everything is provisional, nothing is mutable.** Never present a thought or engram as final. Replace one
  by superseding it; the old version stays.
- **Commit messages** follow Conventional Commits, with a custom `mem` type for memory-only commits; see
  [`CONTRIBUTING.md`](CONTRIBUTING.md#commit-messages). CI lints them.
- **Memory commits itself:** the Claude Code `Stop` hook runs `bin/geniza commit` at the end of every turn, which
  commits new memory alone as `mem: record …`. Don't stage or commit memory with code; commit only the code.
- **After changes,** run `bin/geniza check` (the provenance DAG and acyclic relations must hold) and
  `bin/geniza index`. Never hand-edit `INDEX.md` files or the generated part of topic READMEs.
