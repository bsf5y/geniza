# recall

The tool that records and queries this project's memory (`thoughts/` and `engrams/`), and its only
implementation. [`bin/recall`](../bin/recall) is a symlink to the release build, so it works once built:

```sh
cargo build --release --manifest-path cli/Cargo.toml   # from the repository root; once per clone and after changes
bin/recall orient
```

Building needs Rust 1.89 or later (`rust-version` in `Cargo.toml`; the crate uses edition 2024 and std file
locking). The crate is a single binary with no library target.

The memory root is `$MEMORY_DIR` if set; otherwise the nearest directory above the executable (then above the
working directory) that contains `thoughts/` or `engrams/`. Dependencies: `clap` (command line), `jiff` (time),
`serde_json` (JSON output), `anyhow` (errors), `uuid` (UUIDv7 IDs), `shlex` (stored views), `regex`, `sha1`/`sha2`,
`tempfile` (merge driver), and `libc` (only for `O_NOFOLLOW`). The crate has no `unsafe` code.

Stored timestamps (`created`, `materialized`) are RFC 3339 with an offset; `check` reports any other spelling.
`--since`/`--until` also accept a date or partial date (`2026`, `2026-12`, `2026-12-04`) or a datetime without an
offset, read in the system time zone (`TZ` is honored).

## Recording on and off

`bin/recall memory off` pauses recording in this clone; `bin/recall memory on` resumes it; `bin/recall memory
status [--json]` shows which. The state is per clone, in git config (`recall.recording`, `recall.recordingOffSince`):
never committed, shared by worktrees, on by default and outside a git checkout. While it is off:

- Commands that record memory (`new`, `resolve`, `summarize`, `refresh`, `topic …`, `engram …` except `show`)
  refuse and exit 1. Everything else, including `index` and `check`, still works.
- A canary keeps the gap visible: every other `recall` command warns on stderr (the pre-commit hook's `check`
  included), `orient` shows it first (and `"recording"` in `--json`), and the Claude Code `SessionStart` and
  `UserPromptSubmit` hooks in `.claude/settings.json` run `bin/recall memory status --canary`, which prints the
  warning into the agent's context only while recording is off.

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
- Errors are one-line `recall:` messages with exit status 1 (Python crashed with a traceback on, e.g.,
  `search --until 2026-13`); usage errors exit with status 2.
- `check`'s tag-emergence suggestions list tags that tie on count in first-seen order (Python: hash order).
- `--limit`, `--recent`, and `--depth` take non-negative numbers (Python sliced from the end for negative ones).
- A writer that cannot take the write lock (`.recall.lock`) fails instead of writing unlocked, and `engram show`
  no longer takes the lock.
- The merge driver fails, leaving our side untouched, when `git merge-file` cannot run; conflict markers are
  always labeled `ours`, `base`, and `theirs`.
- Names that come from the filesystem (topic directories in `orient` and `check`, the file-stem fallback for an
  item without a `title`) have control characters neutralized before printing (`tests/sanitize.rs`).
