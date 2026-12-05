# Memory

This project keeps its memory here, managed with geniza: every input, note,
question, and conclusion is stored as Markdown under version control.

| Directory | Memory | Holds |
|---|---|---|
| [`thoughts/`](thoughts/README.md) | Sequential | The stream of thinking, by date: inputs, notes, questions, and every act on memory |
| [`engrams/`](engrams/README.md) | Episodic | What was concluded (concepts, decisions, outcomes, …), in a tree of topic directories |
| `artifacts/` | Episodic | Files of any type that engrams carry (`engram new --file`), stored by engram and recorded by sha256 |

Memory is **immutable**: nothing is edited or deleted, only superseded by newer records. Status such as
*superseded* or *resolved* is derived from those records.

## Setup, once per clone

Install `geniza` (`cargo install --git <geniza repository> geniza`), then, from anywhere in the project:

```sh
geniza init      # installs the git hooks and the merge driver; never overwrites anything
```

## Quick start

```sh
geniza orient                       # a bounded overview: start here
geniza search TERMS                 # find thoughts and engrams (--json for agents)
geniza show ID --body               # one item with its provenance, relations, and questions
geniza questions                    # open questions
geniza check && geniza index        # after recording anything
```

Everything else in this directory is part of the store: `hooks/` (the git hooks `geniza setup` links),
`.gitattributes` (the merge driver for generated files), and `.memory-baseline` (the commit from which
`geniza check --history` audits). The full reference is in [`thoughts/README.md`](thoughts/README.md).
