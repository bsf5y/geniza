# Thoughts Index

The master index of the project's memory store. Rules and conventions are in
[`README.md`](README.md). Every entry is provisional and may be elaborated,
reduced, or superseded.

**Next available ID:** `T0006` *(last sequential ID. UUIDv7 replaces these at migration; see T0005)*

## Topic directories

| Directory          | Topic                                  | Thoughts                |
|--------------------|----------------------------------------|-------------------------|
| [`meta/`](meta/)   | The thoughts store itself; project origin | T0001, T0002, T0003  |
| *(root inbox)*     | Thoughts not yet classified            | T0004, T0005            |

## All thoughts

| ID    | Title                                                                                      | Kind     | Status      | Tags                                | Supersedes | Superseded by |
|-------|--------------------------------------------------------------------------------------------|----------|-------------|-------------------------------------|------------|---------------|
| T0001 | [Thoughts directory as the project's memory store](meta/T0001-thoughts-memory-store.md)    | decision | implemented | meta, memory, process, conventions  | —          | T0003 (layout detail only) |
| T0002 | [Origin prompt and project premise](meta/T0002-origin-prompt.md)                           | concept  | exploring   | meta, origin, premise               | —          | —             |
| T0003 | [Emergent topic directories for human navigation](meta/T0003-emergent-topic-directories.md) | decision | implemented | meta, memory, conventions, layout   | T0001 (layout detail only) | — |
| T0004 | [`thoughts` CLI for querying the thought history](T0004-thoughts-cli.md)                  | decision | proposed    | tooling, cli, memory, retrieval     | —          | —             |
| T0005 | [Spawn tree — thought provenance across agents](T0005-spawn-tree-provenance.md)           | decision | decided     | memory, provenance, agents, schema  | —          | —             |

## By status

- **exploring:** T0002
- **proposed:** T0004
- **decided:** T0005
- **implemented:** T0001, T0003
- **superseded:** —
- **abandoned:** —

## By tag

- **agents:** T0005
- **cli:** T0004
- **conventions:** T0001, T0003
- **layout:** T0003
- **memory:** T0001, T0003, T0004, T0005
- **meta:** T0001, T0002, T0003
- **origin:** T0002
- **premise:** T0002
- **process:** T0001
- **provenance:** T0005
- **retrieval:** T0004
- **schema:** T0005
- **tooling:** T0004

## Open questions (across thoughts)

- How should INDEX.md be maintained (by hand or generated)? (T0001)
- What does "paradigm" mean in this project? (T0002)
- What is the project meant to produce? (T0002)
- Are 3 (emerge) and 12 (split) the right directory thresholds? (T0003)
- Should a script check that paths and links still resolve after moves? (T0003)
- Where should the CLI live (`bin/` or `tools/`)? (T0004)
- Should AI-to-sub-agent spawn prompts always be recorded as input thoughts? (T0005)
- How do thinkers outside this repo learn their parent thought ID? (T0005)
- Should trivial commands (e.g. `/commit`) count as input thoughts? (T0005)
