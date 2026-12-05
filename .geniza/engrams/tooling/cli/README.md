# cli

Engrams about the command-line tools that record and query memory (`bin/geniza`, formerly `bin/thoughts`).

<!-- generated below by `geniza index`; edit only the description above this line -->

## Engrams

| ID | Alias | Engram | Kind | Status | Topic | Formed from | Links | Tags |
|----|-------|--------|------|--------|-------|-------------|-------|------|
| `b2953f21` | T0004 | [`thoughts` CLI for querying the thought history](thoughts-cli-for-querying-the-thought-history-b2953f21.md) | decision | implemented | tooling/cli | `7783b1e6` | relates-to `8375e982`, relates-to `fa42a153`, relates-to `8650fc9e`, relates-to `2394f9ed` | tooling, cli, memory, retrieval |
| `2394f9ed` | — | [bin/thoughts phase 1 and the UUIDv7 migration](bin-thoughts-phase-1-and-the-uuidv7-migration-2394f9ed.md) | implementation | implemented | tooling/cli | `efc3c5be` | — | tooling, cli, migration |
| `6b13ca41` | — | [recall: one CLI to record and query thoughts and engrams](recall-one-cli-to-record-and-query-thoughts-and-en-6b13ca41.md) | implementation | implemented | tooling/cli | `db8d0776` | depends-on `ce150f54`, refines `b2953f21` | tooling, cli, recall |
| `1641510c` | — | [recall: questions, resolve, summarize, summaries, refresh](recall-questions-resolve-summarize-summaries-refre-1641510c.md) | implementation | implemented | tooling/cli | `8430988c` | depends-on `35f89f1e`, refines `6b13ca41` | recall, questions, summaries |
| `a28ccc56` | — | [Review step 1: self-contained recall defects fixed, with a test suite](review-step-1-self-contained-recall-defects-fixed-a28ccc56.md) | outcome | implemented | tooling/cli | `4e4c5e86` | relates-to `6b13ca41`, relates-to `277d0712` | review, tooling, tests |
| `89af13cc` | — | [recall re-implemented in Rust under cli/, verified by differential parity tests](recall-re-implemented-in-rust-under-cli-verified-b-89af13cc.md) | implementation | superseded | tooling/cli | `eef87b5e` | relates-to `a28ccc56` | rust, recall |
| `ed4d390e` | — | [recall is a Rust CLI under cli/, built on common crates; the Python bin/recall is retired](recall-is-a-rust-cli-under-cli-built-on-common-cra-ed4d390e.md) | implementation | implemented | tooling/cli | `703d8e1a` | relates-to `a28ccc56`, supersedes `89af13cc` | rust, recall |
| `ac18d470` | — | [commands.rs split into one module per command group; cli depends on commands, not the reverse](commands-rs-split-into-one-module-per-command-grou-ac18d470.md) | implementation | implemented | tooling/cli | `56168978` | relates-to `ab8da047` | rust, recall |
| `f3885e07` | — | [Review clean-up of the Rust recall: bug fixes, binary-only crate, rustfmt, edition 2024](review-clean-up-of-the-rust-recall-bug-fixes-binar-f3885e07.md) | implementation | implemented | tooling/cli | `65db329e` | relates-to `ab8da047` | rust, recall |
| `9d24c6bc` | — | [Recording can be switched off per clone; refused writes and a canary keep the gap visible](recording-can-be-switched-off-per-clone-refused-wr-9d24c6bc.md) | implementation | exploring | tooling/cli | `6c66d40b` | — |  |
| `90cd7c44` | — | [Session ledger, recall sessions, and gap notes on memory on](session-ledger-recall-sessions-and-gap-notes-on-me-90cd7c44.md) | implementation | exploring | tooling/cli | `5e203f85` | depends-on `b4506412`, refines `9d24c6bc` | sessions |
| `75ee0a86` | — | [recall is renamed geniza and embeds in other projects: cargo install, then geniza init creates .geniza/](recall-is-renamed-geniza-and-embeds-in-other-proje-75ee0a86.md) | implementation | implemented | tooling/cli | `6d998a4d`, `99b214c7` | refines `d1b1fff1`, relates-to `ed4d390e` | geniza, embedding, init |
| `179bdf16` | — | [This repository's memory moved into .geniza/; the top-level layout is no longer discovered](this-repository-s-memory-moved-into-geniza-the-top-179bdf16.md) | implementation | implemented | tooling/cli | `3eb30722` | refines `75ee0a86` | geniza, embedding, layout |
| `69d63121` | — | [The SessionStart hook puts the orient overview into the agent's context](the-sessionstart-hook-puts-the-orient-overview-int-69d63121.md) | implementation | superseded | tooling/cli | `6d242b0a` | refines `4c4300ea` | hooks |
| `b1563461` | — | [The SessionStart hook puts the orient overview into the agent's context](the-sessionstart-hook-puts-the-orient-overview-int-b1563461.md) | implementation | implemented | tooling/cli | `ade1b5cc` | refines `4c4300ea`, supersedes `69d63121` | hooks |
| `7cddce2d` | — | [The capture gap check flags unrecorded durable changes per input, not inputs without an engram](the-capture-gap-check-flags-unrecorded-durable-cha-7cddce2d.md) | decision | superseded | tooling/cli | `94892764` | refines `4c4300ea` |  |
| `43327688` | — | [Capture logs prompts in the ledger, detects durable changes per turn, and nudges at Stop](capture-logs-prompts-in-the-ledger-detects-durable-43327688.md) | decision | exploring | tooling/cli | `792fae1e` | refines `4c4300ea`, supersedes `7cddce2d` |  |
| `95970435` | — | [Session ledger events carry milliseconds, and the Stop hook is logged, to measure turn latency](session-ledger-events-carry-milliseconds-and-the-s-95970435.md) | implementation | implemented | tooling/cli | `1d71fdc1` | refines `90cd7c44` | sessions, latency |
| `85175792` | — | [geniza init never writes through a symbolic link planted in the project](geniza-init-never-writes-through-a-symbolic-link-p-85175792.md) | decision | implemented | tooling/cli | `1d71fdc1` | refines `75ee0a86` | init, security |
| `290a6fa6` | — | [Writes proceed with a warning on a filesystem without file locks; other lock errors still refuse](writes-proceed-with-a-warning-on-a-filesystem-with-290a6fa6.md) | implementation | implemented | tooling/cli | `d249512f` | refines `f3885e07` |  |
| `5abbd025` | — | [geniza init prints an optional CI job that runs check --history](geniza-init-prints-an-optional-ci-job-that-runs-ch-5abbd025.md) | implementation | implemented | tooling/cli | `b2ec9465` | refines `75ee0a86` |  |
| `9e53eb1b` | — | [Front matter will migrate from YAML to TOML](front-matter-will-migrate-from-yaml-to-toml-9e53eb1b.md) | decision | superseded | tooling/cli | `e7eb6322` | refines `ed4d390e` | front-matter, toml, rust |
| `bbddd585` | — | [Front matter migrates from YAML to TOML in one audited pass; YAML support is dropped](front-matter-migrates-from-yaml-to-toml-in-one-aud-bbddd585.md) | decision | superseded | tooling/cli | `26cd4563` | refines `ed4d390e`, supersedes `9e53eb1b` | front-matter, toml, rust |
| `dbb577f2` | — | [Front matter migrates from YAML to TOML in one audited pass; YAML support is dropped](front-matter-migrates-from-yaml-to-toml-in-one-aud-dbb577f2.md) | decision | decided | tooling/cli | `a636a76f` | refines `ed4d390e`, supersedes `bbddd585` | front-matter, toml, rust |
| `77437a09` | — | [The domain model becomes fully typed as part of the TOML migration](the-domain-model-becomes-fully-typed-as-part-of-th-77437a09.md) | decision | decided | tooling/cli | `c77d1b22` | refines `ab8da047`, relates-to `dbb577f2` | rust, types, front-matter |
| `6a134c2d` | — | [geniza sessions reports turn latency: median and max per session, each turn with --turns](geniza-sessions-reports-turn-latency-median-and-ma-6a134c2d.md) | implementation | implemented | tooling/cli | `c43c92cb` | refines `95970435` | sessions, latency |
| `0f6b9840` | — | [A superseded resolution is withdrawn: its question reopens and can be resolved again](a-superseded-resolution-is-withdrawn-its-question-0f6b9840.md) | implementation | implemented | tooling/cli | `19abaa0e` | — | questions, supersession |
| `8377e7bf` | — | [geniza check fails when an INDEX.md or topic README differs from a fresh geniza index](geniza-check-fails-when-an-index-md-or-topic-readm-8377e7bf.md) | decision | decided | tooling/cli | `19abaa0e`, `5b8bfeca` | relates-to `fa42a153` | index, check |

Up: [engrams index](../../INDEX.md).
