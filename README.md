# Any Paradigm you can imagine

This repository keeps its own memory: every input, note, question, and conclusion is stored as Markdown under
version control, and `bin/recall` records and queries it.

| Directory | Memory | Holds |
|---|---|---|
| [`thoughts/`](thoughts/README.md) | Working (sequential) | The stream of thinking, by date: inputs, notes, questions, and every act on memory |
| [`engrams/`](engrams/README.md) | Episodic | What was concluded (concepts, decisions, outcomes, …), in a tree of topic directories |
| `artifacts/` | Episodic | Files of any type that engrams carry (`engram new --file`), stored by engram and recorded by sha256 |

Memory is **immutable**: nothing is edited or deleted, only superseded by newer records. Status such as
*superseded* or *resolved* is derived from those records.

## Setup

- **Python 3.9+**, standard library only.
- **Install the hooks and the merge driver** in each clone. `bin/recall check` warns about any that are missing.

  ```sh
  ln -s ../../bin/hooks/pre-commit .git/hooks/pre-commit   # check: memory unchanged, graphs valid
  ln -s ../../bin/hooks/pre-push   .git/hooks/pre-push     # check --history: audit commits since the baseline
  ln -s ../../bin/hooks/post-merge .git/hooks/post-merge   # rebuild the indexes after a merge
  git config merge.recall.driver 'bin/recall merge-driver %O %A %B %P'   # generated files never conflict
  ```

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
- **Instructions for AI agents:** [`CLAUDE.md`](CLAUDE.md).
- **Generated indexes:** [`thoughts/INDEX.md`](thoughts/INDEX.md) and [`engrams/INDEX.md`](engrams/INDEX.md).

## Tests

```sh
python3 -m unittest discover -s tests
```

Each test runs `bin/recall` against a fresh temporary store (`MEMORY_DIR`), so the project's own memory is never
touched. One test uses Ruby, if installed, as an independent YAML parser.
