# Any Paradigm you can imagine

This repository keeps its own memory: every input, note, question, and conclusion is stored as Markdown under
version control, and `bin/recall` records and queries it.

| Directory | Memory | Holds |
|---|---|---|
| [`thoughts/`](thoughts/README.md) | Sequential | The stream of thinking, by date: inputs, notes, questions, and every act on memory |
| [`engrams/`](engrams/README.md) | Episodic | What was concluded (concepts, decisions, outcomes, …), in a tree of topic directories |
| `artifacts/` | Episodic | Files of any type that engrams carry (`engram new --file`), stored by engram and recorded by sha256 |

Memory is **immutable**: nothing is edited or deleted, only superseded by newer records. Status such as
*superseded* or *resolved* is derived from those records.

## Setup

- **Build `recall`** (a Rust CLI in [`cli/`](cli/README.md); needs Rust 1.89 or later). `bin/recall` is a symlink to
  the release build, so build it once per clone, and again after pulling changes to `cli/`:

  ```sh
  cargo build --release --manifest-path cli/Cargo.toml
  ```

- **Install the hooks and the merge driver** in each clone (git never copies them). The command is safe to rerun,
  and never overwrites a hook that is not this project's. `bin/recall orient` and `bin/recall check` report any
  that are missing.

  ```sh
  bin/recall setup
  ```

  It links `.git/hooks/pre-commit` (check: memory unchanged, graphs valid), `pre-push` (check --history: audit
  commits since the baseline), and `post-merge` (rebuild the indexes after a merge) to `bin/hooks/`, and sets
  `merge.recall.driver` so generated files never conflict.

## Quick start

```sh
bin/recall orient                       # a bounded overview: start here
bin/recall search TERMS                 # find thoughts and engrams (--json for agents)
bin/recall show ID --body               # one item with its provenance, relations, and questions
bin/recall questions                    # open questions
bin/recall check && bin/recall index    # after recording anything
```

- **Full CLI reference and conventions:** [`thoughts/README.md`](thoughts/README.md).
- **Topics and relations:** [`engrams/README.md`](engrams/README.md).
- **Instructions for AI agents:** [`AGENTS.md`](AGENTS.md) (Claude Code reads it directly, v2.1.277+).
- **Generated indexes:** [`thoughts/INDEX.md`](thoughts/INDEX.md) and [`engrams/INDEX.md`](engrams/INDEX.md).

## Tests

```sh
cargo test --manifest-path cli/Cargo.toml
```

Each test runs `recall` against a fresh temporary store (`MEMORY_DIR`), so the project's own memory is never
touched; see [`cli/README.md`](cli/README.md). One test uses Ruby, if installed, as an independent YAML parser.
