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

## Setup

This is geniza's own repository: `bin/geniza` is the build of [`../cli/`](../cli/README.md). See the
[top-level README](../README.md#setup).

## Quick start

```sh
bin/geniza orient                       # a bounded overview: start here
bin/geniza search TERMS                 # find thoughts and engrams (--json for agents)
bin/geniza show ID --body               # one item with its provenance, relations, and questions
bin/geniza questions                    # open questions
bin/geniza check && bin/geniza index    # after recording anything
```

Everything else in this directory is part of the store: `hooks/` (the git hooks `geniza setup` links),
`.gitattributes` (the merge driver for generated files), and `.memory-baseline` (the commit from which
`geniza check --history` audits). The full reference is in [`thoughts/README.md`](thoughts/README.md).
