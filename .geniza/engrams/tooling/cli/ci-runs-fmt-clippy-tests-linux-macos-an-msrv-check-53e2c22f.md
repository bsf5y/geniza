+++
id = "01a245c4-cc44-7551-80ae-d3a553e2c22f"
title = "CI runs fmt, clippy, tests (Linux, macOS), an MSRV check, and check --history with a fresh build"
kind = "implementation"
status = "exploring"
author = "ai:claude-opus-5-5"
agent = "claude-code:46513208-d696-4795-8a93-e4ada307e0b8"
created = 2026-12-05T04:34:14-06:00
formed_from = ["01a245c4-cc0d-70be-a0e8-4472f5735724"]
links = [{ rel = "relates-to", to = "01a24294-7577-7777-834c-480eab8da047" }, { rel = "relates-to", to = "01a2432b-7ad5-739a-9bc5-5eadf3885e07" }]
+++

# CI runs fmt, clippy, tests (Linux, macOS), an MSRV check, and check --history with a fresh build

> Provisional: this may be elaborated, reduced, or superseded later.

`.github/workflows/ci.yml` closes review `ab8da047` finding 10 (left out of scope in `f3885e07`). It runs on
pushes to `main`/`dev`, on pull requests, and by hand:

- **lint** (Ubuntu): `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`.
- **test** (Ubuntu and macOS): `cargo test --locked`. Linux catches platform assumptions made on the macOS dev
  machine (file locks, paths); Ubuntu runners have Ruby, so the independent YAML parser test runs too.
- **msrv** (Ubuntu): `cargo check --all-targets --locked` on Rust 1.89, the `rust-version` in `cli/Cargo.toml`.
  The workflow pins the toolchain by hand; bump both together.
- **memory** (Ubuntu, full history): builds the release binary from the same commit, then runs
  `bin/geniza check --history`. This is the job `geniza init` prints for embedding projects, except the binary
  comes from this commit rather than `cargo install`, so the audit never runs with a stale build. The other half
  of finding 10 (local hooks use whatever binary was last built) stays as resolved in `ecce6df1`: no auto-rebuild.

Verified before committing: all four jobs' commands pass locally, including in a fresh clone with no global git
config and `TZ=UTC`, and on Rust 1.89. Not yet run on GitHub.
