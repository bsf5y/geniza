# Any Paradigm you can imagine

This repository keeps its own memory: every input, note, question, and conclusion is stored as Markdown under
version control, and `bin/geniza` records and queries it.

| Directory | Memory | Holds |
|---|---|---|
| [`.geniza/thoughts/`](.geniza/thoughts/README.md) | Sequential | The stream of thinking, by date: inputs, notes, questions, and every act on memory |
| [`.geniza/engrams/`](.geniza/engrams/README.md) | Episodic | What was concluded (concepts, decisions, outcomes, …), in a tree of topic directories |
| `.geniza/artifacts/` | Episodic | Files of any type that engrams carry (`engram new --file`), stored by engram and recorded by sha256 |

Memory is **immutable**: nothing is edited or deleted, only superseded by newer records. Status such as
*superseded* or *resolved* is derived from those records.

## Setup

- **Build `geniza`** (a Rust CLI in [`cli/`](cli/README.md); needs Rust 1.89 or later). `bin/geniza` is a symlink to
  the release build, so build it once per clone, and again after pulling changes to `cli/`:

  ```sh
  cargo build --release --manifest-path cli/Cargo.toml
  ```

- **Install the hooks and the merge driver** in each clone (git never copies them). The command is safe to rerun,
  and never overwrites a hook that is not this project's. `bin/geniza orient` and `bin/geniza check` report any
  that are missing.

  ```sh
  bin/geniza setup
  ```

  It links `.git/hooks/pre-commit` (check: memory unchanged, graphs valid), `pre-push` (check --history: audit
  commits since the baseline), and `post-merge` (rebuild the indexes after a merge) to `.geniza/hooks/`, and sets
  `merge.geniza.driver` so generated files never conflict.

## Using geniza in other projects

This repository is also where **geniza**, the memory tool, is developed. Any project can keep its memory with it, in
a `.geniza/` directory:

```sh
cargo install --git <this repository> geniza     # or, from a clone: cargo install --path cli
cd <project> && geniza init                       # once per clone; safe to rerun, never overwrites
```

`geniza init` creates the store, adds a memory section to the project's `AGENTS.md` (or `CLAUDE.md`) and geniza's
Claude Code hooks to `.claude/settings.json`, and installs the clone's git hooks and merge driver. See
[`cli/README.md`](cli/README.md#embedding-geniza-in-another-project).

## Quick start

```sh
bin/geniza orient                       # a bounded overview: start here
bin/geniza search TERMS                 # find thoughts and engrams (--json for agents)
bin/geniza show ID --body               # one item with its provenance, relations, and questions
bin/geniza questions                    # open questions
bin/geniza check && bin/geniza index    # after recording anything
```

- **Full CLI reference and conventions:** [`.geniza/thoughts/README.md`](.geniza/thoughts/README.md).
- **Topics and relations:** [`.geniza/engrams/README.md`](.geniza/engrams/README.md).
- **Instructions for AI agents:** [`AGENTS.md`](AGENTS.md) (Claude Code reads it directly, v2.1.277+).
- **Generated indexes:** [`.geniza/thoughts/INDEX.md`](.geniza/thoughts/INDEX.md) and [`.geniza/engrams/INDEX.md`](.geniza/engrams/INDEX.md).

## Tests

```sh
cargo test --manifest-path cli/Cargo.toml
```

Each test runs `geniza` against a fresh temporary store (`MEMORY_DIR`), so the project's own memory is never
touched; see [`cli/README.md`](cli/README.md). One test uses Ruby, if installed, as an independent YAML parser.
