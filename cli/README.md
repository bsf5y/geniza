# geniza

The tool that records and queries this project's memory (`.geniza/thoughts/` and `.geniza/engrams/`), and its only
implementation. [`bin/geniza`](../bin/geniza) is a symlink to the release build, so it works once built:

```sh
cargo build --release --manifest-path cli/Cargo.toml   # from the repository root; once per clone and after changes
bin/geniza orient
```

Building needs Rust 1.89 or later (`rust-version` in `Cargo.toml`; the crate uses edition 2024 and std file
locking). The crate is a single binary with no library target.

The memory root is `$GENIZA_DIR` (or the older `$MEMORY_DIR`, which the tests use to point at a temporary store)
if set; otherwise the nearest `.geniza/` above the working directory, then above the executable.

Dependencies: `clap` (command line), `jiff` (time), `serde_json` (JSON output), `anyhow` (errors), `uuid` (UUIDv7
IDs), `shlex` (stored views), `regex`, `sha1`/`sha2`, `tempfile` (merge driver), and `libc` (only for
`O_NOFOLLOW`). The crate has no `unsafe` code.

Stored timestamps (`created`, `materialized`) are RFC 3339 with an offset; `check` reports any other spelling.
`--since`/`--until` also accept a date or partial date (`2026`, `2026-12`, `2026-12-04`) or a datetime without an
offset, read in the system time zone (`TZ` is honored).

## Embedding geniza in another project

Other projects use geniza as their memory store: install the binary, then run `geniza init` in the project.

```sh
cargo install --git <this repository> geniza     # or, from a clone: cargo install --path cli
cd <project> && geniza init                       # once per clone; safe to rerun, never overwrites
```

`init` works at the top of the git work tree holding the working directory (or `geniza init DIR`) and creates only
what is missing, reporting each step:

- **The store, `.geniza/`:** `thoughts/` and `engrams/` with their README and TEMPLATE files, a `README.md`,
  `.gitignore` (the write lock), `.gitattributes` (the merge driver for generated files), and `hooks/`
  (`pre-commit`, `pre-push`, `post-merge`; each runs `geniza` from PATH). The files come from
  [`templates/`](templates/), compiled into the binary.
- **The history baseline, `.geniza/.memory-baseline`:** HEAD when memory was embedded, so `check --history` audits
  every commit that touches memory. In a repository with no commits yet it is skipped; rerun `init` after the first
  commit.
- **Agent instructions:** a memory section (between `<!-- geniza: begin … -->` and `<!-- geniza: end -->`) appended
  to `AGENTS.md`, else to `CLAUDE.md`, else to a new `AGENTS.md`. Never added twice (`--no-agents` skips it).
- **Claude Code hooks:** `geniza hook <event>` entries in `.claude/settings.json` for the session ledger, the
  recording canary, and the `orient` overview at session start, added beside whatever is there
  (`--no-claude-hooks` skips them).
- **This clone:** what `geniza setup` does (links the hooks from `.git/hooks`, configures
  `merge.geniza.driver = geniza merge-driver %O %A %B %P`), then `geniza index`.

The git checks work when the store is below the top of the work tree: `check` and `check --history` read paths
relative to the memory root (`git diff --relative`, `git log --relative`, `HEAD:./path`).

This repository uses the same layout as any host. The one difference is that it ships its own build, `bin/geniza`:
its hooks run that, and `setup` configures `merge.geniza.driver` as `bin/geniza merge-driver …` whenever the project
has a `bin/geniza`.

## Recording on and off

`bin/geniza memory off` pauses recording in this clone; `bin/geniza memory on` resumes it; `bin/geniza memory
status [--json]` shows which. The state is per clone, in git config (`geniza.recording`, `geniza.recordingOffSince`):
never committed, shared by worktrees, on by default and outside a git checkout. While it is off:

- Commands that record memory (`new`, `resolve`, `summarize`, `refresh`, `topic …`, `engram …` except `show`)
  refuse and exit 1. Everything else, including `index` and `check`, still works.
- A canary keeps the gap visible: every other `geniza` command warns on stderr (the pre-commit hook's `check`
  included), `orient` shows it first (and `"recording"` in `--json`), and the Claude Code `SessionStart` and
  `UserPromptSubmit` hooks in `.claude/settings.json` run `bin/geniza memory status --canary`, which prints the
  warning into the agent's context only while recording is off.

## Sessions and gaps

A session is one Claude Code `session_id`. Each SessionStart opens a *segment* of it (`startup`, `resume`,
`compact`, `clear`, `fork`). A sub-agent is a sub-thinker of its session, with `agent` set to
`claude-code:<session>/<spawn short id>` (`geniza whoami --child <spawn input>`). The full definition is in engram
`b4506412`.

- **Ledger:** the Claude Code hooks in `.claude/settings.json` run `bin/geniza hook <event>` (hidden from help; it
  never fails). It appends one JSON line per event to `<git common dir>/geniza/sessions.jsonl`, which is per clone
  and never committed: session start and end, each prompt (its time only, never its text), subagent start and stop,
  and whether recording was on. `memory off` and `memory on` add markers.
- **Session ID:** the SessionStart hook also exports `RECALL_SESSION` (the hook's authoritative `session_id`)
  through `CLAUDE_ENV_FILE`. Items are stamped from it, or from `$CLAUDE_CODE_SESSION_ID`, which can be stale after
  `--continue`. Inputs that an AI records for a human are stamped too.
- **Overview:** the SessionStart hook prints the `orient` overview (without colors) into the agent's context on
  `startup`, `clear`, and `compact`, so the agent need not run it. It skips `resume` and `fork`, whose transcripts
  already carry it, unless Claude Code reports the session idle for an hour or more (`seconds_since_last_response`):
  other sessions may have recorded memory since.
- **Queries:** `geniza sessions [--gaps] [--since …] [--json]` lists sessions with their segments, prompts,
  subagents, items, and gap. `search --agent <fragment>` finds what a session and its sub-agents recorded.
- **Gaps:** a gap is prompts submitted while recording was off (idle time doesn't count). When recording is
  turned back on, `memory on` records the gap since the last `memory off` as one `note` thought, tagged `gap`. The
  note lists each session and its subagent IDs, so their transcripts can be found. `--no-note` skips it.

## Tests

```sh
cargo test                                   # everything
cargo test --bins                            # unit tests
cargo test --test cli --test cli_extended    # CLI tests: every command and flag, each on a fresh store
cargo test --test golden                     # snapshots of index output and check findings; the real memory
cargo clippy --all-targets -- -D warnings    # lints are configured in Cargo.toml ([lints])
cargo fmt --check                            # formatting is rustfmt's, configured in rustfmt.toml
```

- `tests/cli.rs` holds the CLI-level tests originally ported from the Python tool; `tests/cli_extended.rs` covers
  every other command and flag; `tests/sanitize.rs` covers terminal-escape injection via file names.
- `tests/golden.rs` compares the files `index` writes (on a rich store and on a legacy layout) and `check`'s
  findings on a store with every kind of hard error with the snapshots in `tests/golden/`, after normalizing IDs,
  timestamps, and digests.
  It also requires the project's own memory (a copy) to pass `check`, read without errors, and index
  idempotently. After an intended change, regenerate with `RECALL_GOLDEN_BLESS=1 cargo test --test golden` and
  review the diff.

## History

`recall` was first written in Python (`bin/recall`, retired; see git history), then ported to Rust byte for byte,
then made idiomatic. Changes from the Python tool:

- The command line is clap's: its help and error wording, `--version`, and no abbreviated long options (`--t`).
  `--view` accepts values that start with `-`.
- JSON output is UTF-8 (`"é"`, not `"\u00e9"`).
- Errors are one-line `geniza:` messages with exit status 1 (Python crashed with a traceback on, e.g.,
  `search --until 2026-13`); usage errors exit with status 2.
- `check`'s tag-emergence suggestions list tags that tie on count in first-seen order (Python: hash order).
- `--limit`, `--recent`, and `--depth` take non-negative numbers (Python sliced from the end for negative ones).
- A writer that cannot take the write lock (`.geniza.lock`) fails instead of writing unlocked, and `engram show`
  no longer takes the lock.
- The merge driver fails, leaving our side untouched, when `git merge-file` cannot run; conflict markers are
  always labeled `ours`, `base`, and `theirs`.
- Names that come from the filesystem (topic directories in `orient` and `check`, the file-stem fallback for an
  item without a `title`) have control characters neutralized before printing (`tests/sanitize.rs`).
