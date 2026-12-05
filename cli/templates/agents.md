<!-- geniza: begin (added by `geniza init`; edit freely, `geniza init` only adds this section when it is missing) -->
## Project memory: `.geniza/`

This project keeps two kinds of memory in [`.geniza/`](.geniza/README.md), both managed with `geniza`:

- **Thoughts** ([`.geniza/thoughts/`](.geniza/thoughts/README.md)) are *sequential memory*: the stream of thinking
  in order, stored as dated files. They hold inputs, notes, questions, resolutions, links, topology changes, and
  summaries.
- **Engrams** ([`.geniza/engrams/`](.geniza/engrams/README.md)) are *episodic memory*: what was concluded. They hold
  concepts, decisions, outcomes, implementations, artifacts, and notes, organized into a core topology of topic
  directories, with typed links for further structure.

What to do:

- **Setup:** `geniza` must be on PATH. Once per clone, run `geniza init` (safe to rerun): it installs the git
  hooks and the merge driver, which git never copies into a clone. If `orient` reports "setup incomplete", run it
  before doing anything else.
- **Recording can be switched off** per clone (`geniza memory off|on|status`). While it is off, `orient`, every
  `geniza` command, and a session hook say so, and commands that record refuse. Then don't record, and don't turn
  it back on yourself: tell the human, who decides.
- **Before starting work:** run `geniza orient`, a bounded overview (counts, recent inputs, in-flight engrams,
  topics). In Claude Code the SessionStart hook already puts it in your context; run it again only to refresh it
  or if it is missing. Drill down only as needed: `geniza tree <id> --depth 2`, `geniza engrams <topic> --links`. To find
  prior work, use `geniza search <terms>` (`--json` for structured output), `geniza show <id>`, and
  `geniza ancestry <id>`. Check `geniza questions` for open questions your work might answer, and resolve them
  with `geniza resolve <key> --parent <input id> (--answer "…" | --engram <answer engram>)`.
- **When a human gives you input that starts real work:** record it verbatim as an input thought:
  `geniza new --kind input --author human:<name> --recorded-by ai:<model> --title "Input: …" --body - <<'EOF' …`.
  If it replies to an existing thought or engram, make it a child: `--parent <that id>`.
- **Prompt keys** (capture, decision `43327688`): while recording is on, the prompt hook prints a key for each
  prompt (`this prompt is p-3f2a9c`). To record that prompt as an input, prefer `geniza new --from-prompt <key>
  --author human:<name> --recorded-by ai:<model> --title "Input: …"`: it copies the logged text word for word.
  If a turn changes files with nothing recorded, the Stop hook asks once: record the input (and any engram), or,
  when there is nothing worth keeping, `geniza skip <key> --reason "…"`. `geniza sessions --unrecorded` lists the
  prompts still open.
- **When you reach a conclusion, decision, outcome, or artifact:** form an engram from the input:
  `geniza engram new --author ai:<model> --kind decision --topic <path> --from <input id> [--link rel:<id>] --body -`.
  Use `geniza new --kind note|question` only for intermediate working notes worth keeping.
- **Decisions that still need building:** every one becomes a `decision` or `implementation` engram with status
  `decided`, never only a resolution answer (resolve with `--engram <id>`). `orient` lists these under *To build*.
  When it is built, run `geniza engram status <id> implemented --parent <input id>`. A settled engram with
  nothing to build (a fact, a definition, a review) gets `accepted`, not `decided`.
- **Memory is immutable: never edit or delete a thought or engram file.** To change an engram, create a new
  version: `geniza engram supersede <id> --author ai:<model> --from <input id> --body -`. To correct a thought:
  `geniza new … --supersedes <id>`. `geniza check` fails on any modified or deleted memory file (restore it with
  `git restore`), and the pre-commit hook runs it on every commit. Never bypass it with `--no-verify`.
- **Relating and organizing engrams** is always done through commands, each with `--parent <input id>`:
  `geniza engram link|unlink`, `geniza engram move`, and `geniza topic new|rename|move`. Each records the change
  as a thought. **Never `mkdir`, `mv`, or rename anything under `.geniza/` by hand.**
- **You decide the topology.** Topics can nest (`topic new a/b/c --parents`). Nest, split, or move things only
  when the content logically calls for it. Treat `geniza check` suggestions as hints, and record why when you act
  on one.
- **When spawning a sub-agent:** record the prompt you send as an `input` thought (author `ai:<you>`), then pass
  the sub-agent its ID as `THOUGHT_PARENT=<id>` and its thinker path as
  `THOUGHT_AGENT=$(geniza whoami --child <id>)`, along with these instructions.
- **Summaries are materialized views:** `geniza summarize --view "…"` condenses a selection without ever deleting
  it. Run `geniza refresh` when `geniza summaries` shows one is stale. **Never delete source material.**
- **Don't record reflex activity:** simple commands such as `/commit` are tracked by git.
- **Everything is provisional, nothing is mutable.** Never present a thought or engram as final.
- **After changes,** run `geniza check` and `geniza index`. Never hand-edit `INDEX.md` files or the generated
  part of topic READMEs.
<!-- geniza: end -->
