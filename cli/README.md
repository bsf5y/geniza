# recall (Rust)

A Rust re-implementation of [`bin/recall`](../bin/recall), the tool that records and queries this project's
memory (`thoughts/` and `engrams/`). It is a drop-in, behavior-identical port: same commands, flags, output
(text, colors, and JSON), error messages, exit codes, and files written. The Python implementation remains the
reference; nothing in it was changed.

```sh
cargo build --release          # → target/release/recall
target/release/recall orient   # same as bin/recall orient
```

The memory root is `$MEMORY_DIR` if set; otherwise the nearest directory above the executable (then above the
working directory) that contains `thoughts/` or `engrams/`. Dependencies: `regex`, `sha1`, `sha2`, `libc`.

## Tests

```sh
cargo test                                   # everything (parity tests need python3; ~2 min)
cargo test --lib                             # unit tests (ports of the Python pure-function tests, and more)
cargo test --test cli --test cli_extended    # CLI tests: every Python test ported, plus extended coverage
RECALL_TEST_PYTHON=1 cargo test --test cli --test cli_extended   # also run each CLI test against bin/recall
cargo test --test parity -- --nocapture      # Python-vs-Rust differential tests
```

- `tests/cli.rs` ports every CLI-level test in `tests/test_recall.py`; `tests/cli_extended.rs` covers the
  commands and flags the Python suite does not. Each test runs against the Rust binary (`rust_*`) and, with
  `RECALL_TEST_PYTHON=1`, against `bin/recall` (`python_*`), which proves the tests encode the reference behavior.
- `tests/parity.rs` runs both implementations on the same stores and requires identical exit codes, stdout, and
  stderr for ~1,100 read-only invocations per store (three time zones, with and without a terminal for colors),
  identical `index` output, and identical files written (after normalizing IDs and timestamps); it also runs on a
  copy of the project's real memory. `RECALL_PARITY_RUST_PROGRAM=python` checks the harness Python-vs-Python.

## Known, deliberate differences

- Where `bin/recall` crashes with a Python traceback (e.g. `search --until 2026-13`), the port exits with the same
  status and a one-line `recall:` error instead.
- `check`'s tag-emergence suggestions list tags that tie on count in first-seen order; Python lists them in its
  per-process string-hash order, which varies between runs.
- Names that come from the filesystem (topic directories in `orient` and `check`, the file-stem fallback for an
  item without a `title`) have control characters neutralized before printing; `bin/recall` prints them raw,
  which lets a crafted directory or file name inject terminal escape sequences (`tests/sanitize.rs`).
- `--help` text follows argparse's layout but is not guaranteed to be byte-identical.
