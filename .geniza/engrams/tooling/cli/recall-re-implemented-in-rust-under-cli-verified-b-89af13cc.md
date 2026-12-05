+++
id = "01a2421a-2943-7512-bdd2-3e3b89af13cc"
title = "recall re-implemented in Rust under cli/, verified by differential parity tests"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:e788035b-a37a-40fd-bee9-4498c7c0a1f0"
created = 2026-12-04T11:29:00-06:00
formed_from = ["01a241f8-f8f1-71fa-89ff-0e6ceef87b5e"]
links = [{ rel = "relates-to", to = "01a2417f-8cd1-773b-8fcf-99c5a28ccc56" }]
tags = ["rust", "recall"]
+++

# recall re-implemented in Rust under cli/, verified by differential parity tests

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

`recall` now also exists as a Rust binary crate in `cli/` (package and binary `recall`, plus a library). It is a
behavior-identical port of `bin/recall`: the same commands, flags, text, colored and JSON output, error messages,
exit codes, and files written (front matter is byte-identical in layout). The Python implementation is unchanged
and remains the reference. Developed test-first: unit tests for each module were written before the code, and
the integration and parity suites were written (by two sub-agents, prompts in thoughts 51f2ccba and ca5a11b3)
against the Python behavior before the Rust binary existed.

## Test coverage

- 48 unit tests: ports of FrontMatterTests (including the Ruby YAML-validity property), TimeFilterTests,
  AmbiguityTests, IdTests, WriteTests, and test_bullet_styles, plus argparse emulation, time handling, JSON
  output, path safety, derived store state, and selection.
- `cli/tests/cli.rs`: all 49 CLI-level tests of tests/test_recall.py; `cli/tests/cli_extended.rs`: 44 more
  covering every command and flag. Each runs against Rust, and with RECALL_TEST_PYTHON=1 against bin/recall too.
- `cli/tests/parity.rs`: 8 differential suites (~4,600 comparisons) on scenario, legacy-layout, broken, and real
  memory stores, in three time zones and under a pseudo-terminal; `index` output and written files must match.
- Result: everything passes; tests/test_recall.py still passes unchanged.

## Decisions

- Python's argparse behavior (abbreviations, interspersed positionals, error texts, usage wrapping) is emulated in
  `cli/src/args.rs` rather than using clap, because error output and exit codes are part of the contract.
- Where Python crashes with a traceback (`search --until 2026-13`), Rust exits 1 with a clean `recall:` error;
  the parity harness accepts exactly this.
- Tag-emergence ties in `check` are listed in first-seen order; Python's order depends on PYTHONHASHSEED.
- Default memory root: $MEMORY_DIR, else the nearest ancestor of the executable (then of the cwd) holding
  thoughts/ or engrams/.

## Open questions

- Should the hooks (bin/hooks/*) and the merge driver switch to the Rust binary, or keep calling bin/recall?
- Should the Rust binary become the reference implementation, retiring bin/recall?
