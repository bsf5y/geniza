# geniza

`geniza` is the command-line tool behind geniza, a memory management tool for AI agents and the humans who work
with them. It records, queries, and checks a project's memory store (`.geniza/thoughts/`, `.geniza/engrams/`, and
`.geniza/artifacts/`). It is a single Rust binary.

## Installing and embedding

Install the binary, then run `geniza init` in each project that should keep its memory with geniza:

```sh
cargo install --git https://github.com/bsf5y/geniza geniza     # needs Rust 1.89 or later
cd <project> && geniza init                                    # once per clone; safe to rerun, never overwrites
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
  recording canary, the `orient` overview at session start, and capture (see below), added beside whatever is
  there (`--no-claude-hooks` skips them).
- **The clone:** what `geniza setup` does (links the hooks from `.git/hooks`, configures
  `merge.geniza.driver = geniza merge-driver %O %A %B %P`), then `geniza index`.

The git checks work when the store is below the top of the work tree: `check` and `check --history` read paths
relative to the memory root (`git diff --relative`, `git log --relative`, `HEAD:./path`).

## Locating the store

The memory root is `$GENIZA_DIR` (or the older `$MEMORY_DIR`, which the tests use to point at a temporary store)
if set; otherwise the nearest `.geniza/` above the working directory, then above the executable.

Stored timestamps (`created`, `materialized`) are RFC 3339 with an offset; `check` reports any other spelling.
`--since`/`--until` also accept a date or partial date (`2026`, `2026-12`, `2026-12-04`) or a datetime without an
offset, read in the system time zone (`TZ` is honored).

## Recording on and off

`geniza memory off` pauses recording in a clone; `geniza memory on` resumes it; `geniza memory status [--json]`
shows which. The state is per clone, in git config (`geniza.recording`, `geniza.recordingOffSince`): never
committed, shared by worktrees, on by default and outside a git checkout. While it is off:

- Commands that record memory (`new`, `resolve`, `summarize`, `refresh`, `topic …`, `engram …` except `show`)
  refuse and exit 1. Everything else, including `index` and `check`, still works.
- A canary keeps the gap visible: every other `geniza` command warns on stderr (the pre-commit hook's `check`
  included), `orient` shows it first (and `"recording"` in `--json`), and the Claude Code `SessionStart` and
  `UserPromptSubmit` hooks (`geniza hook …`) print the warning into the agent's context only while recording is
  off.

## Sessions and gaps

A session is one Claude Code `session_id`. Each SessionStart opens a *segment* of it (`startup`, `resume`,
`compact`, `clear`, `fork`). A sub-agent is a sub-thinker of its session, with `agent` set to
`claude-code:<session>/<spawn short id>` (`geniza whoami --child <spawn input>`).

- **Ledger:** the Claude Code hooks in `.claude/settings.json` run `geniza hook <event>` (hidden from help; it
  never fails). It appends one JSON line per event to `<git common dir>/geniza/sessions.jsonl`, which is per clone
  and never committed, and readable by its owner only: session start and end, each prompt, each Stop (the agent
  finished its turn), subagent start and stop, the files the agent's tools wrote, and whether recording was on.
  Times are to the millisecond. `memory off` and `memory on` add markers.
- **Session ID:** the SessionStart hook also exports `GENIZA_SESSION` (the hook's authoritative `session_id`)
  through `CLAUDE_ENV_FILE`. Items are stamped from it, or from `$CLAUDE_CODE_SESSION_ID`, which can be stale after
  `--continue`. Inputs that an AI records for a human are stamped too.
- **Overview:** the SessionStart hook prints the `orient` overview (without colors) into the agent's context on
  `startup`, `clear`, and `compact`, so the agent need not run it. It skips `resume` and `fork`, whose transcripts
  already carry it, unless Claude Code reports the session idle for an hour or more (`seconds_since_last_response`):
  other sessions may have recorded memory since.
- **Queries:** `geniza sessions [--gaps] [--turns] [--unrecorded] [--since …] [--json]` lists sessions with their
  segments, prompts, subagents, items, turn latency, gap, and unrecorded prompts. `search --agent <fragment>` finds what a session and its
  sub-agents recorded.
- **Turn latency:** a turn runs from a prompt to the session's first Stop after it that let the agent stop (a Stop
  the capture check held back continues the turn): how long the human waited.
  `sessions` shows the median and maximum over finished turns, and `--turns` lists each one. A turn with no Stop
  before the next prompt or the session's end or next segment (an interrupt, an exit, or still running) is
  *unfinished* and left out of the figures. A Stop with no prompt waiting (a reply to a background task) is not a
  turn.
- **Gaps:** a gap is prompts submitted while recording was off (idle time doesn't count). When recording is
  turned back on, `memory on` records the gap since the last `memory off` as one `note` thought, tagged `gap`. The
  note lists each session and its subagent IDs, so their transcripts can be found. `--no-note` skips it.

## Capture

Memory is still written only when the agent decides to; capture (decision `43327688`) makes forgetting visible
instead of recording every prompt. It does nothing while recording is off.

- **Prompts:** while recording is on, the prompt hook logs each prompt word for word in the ledger under a short
  key, and prints the key into the agent's context:
  `geniza: this prompt is p-3f2a9c. If it starts real work, record it: geniza new --kind input --from-prompt …`.
  `geniza new --from-prompt <key>` records an input whose body is the logged text, so it is word for word by
  construction (the kind defaults to `input`; `--body` is not allowed). Prompts are never recorded
  automatically: thoughts are committed and immutable, so every "yes" and `/commit`, and any pasted secret, would
  stay in the store forever.
- **Durable changes:** the `PostToolUse` hook (matcher `Edit|MultiEdit|Write|NotebookEdit|Bash`) logs the paths
  the file tools wrote, leaving out memory and paths outside the working tree, and whether Bash ran. In a turn where
  Bash ran, the prompt and Stop hooks also take a content hash of the working tree: a digest of every path and its
  git blob ID, with memory left out. Tracked files' IDs come from `git add -u` in a scratch copy of the index;
  untracked files' from `git hash-object` without `-w`, so their contents never enter `.git` (over 8 MiB, and
  symlinks, by size and modification time). A path hashes the same tracked or not, so a commit, even one adding
  new files, doesn't change it, and `/commit` turns count as no change. Past 300 ms (`GENIZA_HASH_BUDGET_MS`) the
  hash is `unknown`, and the tool log alone decides.
- **The Stop check:** a prompt is *open* when its turn changed something durable and it was neither recorded with
  `--from-prompt`, nor followed by any item the session (or its sub-agents) recorded during the turn, nor skipped.
  The Stop hook then returns `{"decision":"block","reason":…}` naming the prompt and the two ways out: record it,
  or `geniza skip <key> --reason "…"`. It holds the agent back at most once per turn, and never when the hook input
  has `stop_hook_active`. A skip is a ledger event, not a thought.
- **Later:** SessionEnd logs the session's open prompts. `orient` counts open prompts in the clone, and
  `sessions --unrecorded` lists them; recording or skipping one later settles it.

## Developing geniza

geniza's own repository records its development with geniza, so its root holds a working `.geniza/` store like
any other project's. The one difference is that it ships its own build: [`bin/geniza`](../bin/geniza) is a symlink
to the release build, the repository's hooks run it, and `setup` configures `merge.geniza.driver` as
`bin/geniza merge-driver …` whenever a project has a `bin/geniza`.

```sh
cargo build --release --manifest-path cli/Cargo.toml   # from the repository root; once per clone and after changes
bin/geniza setup                                       # once per clone: git hooks and merge driver
bin/geniza orient
```

Building needs Rust 1.89 or later (`rust-version` in `Cargo.toml`; the crate uses edition 2024 and std file
locking). The crate is a single binary with no library target. After moving or renaming a clone, run
`cargo clean`: compiled tests embed the binary's absolute path and otherwise fail with "No such file or directory".

Dependencies: `clap` (command line), `jiff` (time), `serde_json` (JSON output), `anyhow` (errors), `uuid` (UUIDv7
IDs), `shlex` (stored views), `regex`, `sha1`/`sha2`, `tempfile` (merge driver), and `libc` (only for
`O_NOFOLLOW`). The crate has no `unsafe` code.

### Tests

```sh
cargo test                                   # everything
cargo test --bins                            # unit tests
cargo test --test cli --test cli_extended    # CLI tests: every command and flag, each on a fresh store
cargo test --test golden                     # snapshots of index output and check findings; the real memory
cargo clippy --all-targets -- -D warnings    # lints are configured in Cargo.toml ([lints])
cargo fmt --check                            # formatting is rustfmt's, configured in rustfmt.toml
```

CI ([`.github/workflows/ci.yml`](../.github/workflows/ci.yml)) runs all three on every push to `main`/`dev` and
every pull request: tests on Linux and macOS, plus `cargo check` on the minimum Rust version (`rust-version`;
keep the workflow's toolchain in step with it). It also builds the binary from the same commit and runs
`geniza check --history` on this repository's own memory, so the audit never uses a stale build.

- `tests/cli.rs` holds the CLI-level tests originally ported from the Python tool; `tests/cli_extended.rs` covers
  every other command and flag; `tests/sanitize.rs` covers terminal-escape injection via file names.
- `tests/golden.rs` compares the files `index` writes (on a rich store and on a legacy layout) and `check`'s
  findings on a store with every kind of hard error with the snapshots in `tests/golden/`, after normalizing IDs,
  timestamps, and digests.
  It also requires the repository's own memory (a copy) to pass `check`, read without errors, and index
  idempotently. After an intended change, regenerate with `GENIZA_GOLDEN_BLESS=1 cargo test --test golden` and
  review the diff.

### History

`recall` was first written in Python (`bin/recall`, retired; see git history), then ported to Rust byte for byte,
then made idiomatic. Changes from the Python tool:

- The command line is clap's: its help and error wording, `--version`, and no abbreviated long options (`--t`).
  `--view` accepts values that start with `-`.
- JSON output is UTF-8 (`"é"`, not `"é"`).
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
