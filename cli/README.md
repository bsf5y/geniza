# recall (Rust)

The tool that records and queries this project's memory (`thoughts/` and `engrams/`). It is the reference
implementation; the Python [`bin/recall`](../bin/recall) it was ported from is being retired. Commands, flags,
`--json` field names, text output, and the on-disk format are the same; see the differences listed below.

```sh
cargo build --release          # → target/release/recall
target/release/recall orient   # same as bin/recall orient
```

The memory root is `$MEMORY_DIR` if set; otherwise the nearest directory above the executable (then above the
working directory) that contains `thoughts/` or `engrams/`. Dependencies: `clap` (command line), `jiff` (time),
`serde_json` (JSON output), `anyhow` (errors), `uuid` (UUIDv7 IDs), `shlex` (stored views), `regex`, `sha1`/`sha2`,
`tempfile` (merge driver), and `libc` (only for `O_NOFOLLOW`). The crate has no `unsafe` code.

Stored timestamps (`created`, `materialized`) are RFC 3339 with an offset; `check` reports any other spelling.
`--since`/`--until` also accept a date or partial date (`2026`, `2026-12`, `2026-12-04`) or a datetime without an
offset, read in the system time zone (`TZ` is honored).

## Tests

```sh
cargo test                                   # everything (the parity suite needs python3; ~2 min)
cargo test --lib                             # unit tests
cargo test --test cli --test cli_extended    # CLI tests: every command and flag, each on a fresh store
CARGO_TARGET_DIR=target-parity cargo test --test parity -- --nocapture   # data compatibility with bin/recall
cargo clippy --all-targets -- -D warnings
```

- `tests/cli.rs` holds the CLI-level tests originally ported from `tests/test_recall.py`; `tests/cli_extended.rs`
  covers every other command and flag; `tests/sanitize.rs` covers terminal-escape injection via file names.
- `tests/parity.rs` is a temporary migration check while `bin/recall` (Python) is retired: both implementations
  run on the same stores, and exit codes and stdout must match (JSON as parsed data; usage errors on the exit code
  only; stderr is not compared); `index` output and written files must match after normalizing IDs and times; it
  also runs on a copy of the project's real memory.

## Differences from bin/recall

- The command line is clap's: its help and error wording, `--version`, and no abbreviated long options (`--t`).
  `--view` accepts values that start with `-`.
- JSON output is UTF-8 (`"é"`, not `"\u00e9"`).
- Where `bin/recall` crashes with a Python traceback (e.g. `search --until 2026-13`), `recall` exits 1 with a
  one-line `recall:` error.
- `check`'s tag-emergence suggestions list tags that tie on count in first-seen order (Python: hash order).
- Names that come from the filesystem (topic directories in `orient` and `check`, the file-stem fallback for an
  item without a `title`) have control characters neutralized before printing (`tests/sanitize.rs`).
