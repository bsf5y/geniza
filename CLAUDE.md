# Agent instructions

## Project memory: `thoughts/`

This project's memory lives in [`thoughts/`](thoughts/README.md). Thoughts form a **spawn tree**:
each input to an agent is a thought, and the agent's results are recorded as its children. Revisions are tree nodes too.

- **Before starting work:** run `bin/thoughts` (or read `thoughts/INDEX.md`) to recover prior concepts and decisions.
- **When a human gives you input that starts real work:** record it verbatim as an input thought:
  `bin/thoughts new --kind input --author human:<name> --recorded-by ai:<model> --title "Input: …" --body - <<'EOF' …`.
  If it replies to an existing thought (e.g. answers a thought's open questions), make it a child: `--parent <that id>`.
- **Record your conclusions, results, decisions, and artifacts** as children of that input:
  `bin/thoughts new --author ai:<model> --parent <input id> …`.
- **When you change an existing thought:** edit it in place, then record the change with
  `bin/thoughts revise <changed id>… --author ai:<model> --parent <input id> --title "…" --body -`.
  Don't add revision-log sections to thought files.
- **When spawning a sub-agent:** record the prompt you send as an `input` thought (author `ai:<you>`), then pass
  its ID to the sub-agent, for example `THOUGHT_PARENT=<id>`, along with the instruction to record results under it.
- **Don't record reflex activity:** simple commands such as `/commit` are tracked by git and other infrastructure.
- **All thoughts are provisional.** Never present a thought as permanent. Never delete one.
  Elaborate or reduce it in place (and record a revision), or supersede it with a new
  thought and link the two in both directions.
- **After changing thoughts,** run `bin/thoughts index`. Never hand-edit `INDEX.md` or the generated part of topic READMEs.
