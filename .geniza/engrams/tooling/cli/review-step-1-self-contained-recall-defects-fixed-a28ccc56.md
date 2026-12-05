+++
id = "01a2417f-8cd1-773b-8fcf-99c5a28ccc56"
title = "Review step 1: self-contained recall defects fixed, with a test suite"
kind = "outcome"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T08:40:07-06:00
formed_from = ["01a24179-7cfe-76d5-9e48-d8bd4e4c5e86"]
links = [{ rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }, { rel = "relates-to", to = "01a24121-6134-7198-8a19-7f1c6b13ca41" }]
tags = ["review", "tooling", "tests"]
+++

# Review step 1: self-contained recall defects fixed, with a test suite

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Step 1 of the 2026-12-04 review (engram `277d0712`) is done: defects 1–4, 6, 7, 9–11, the tool part of B2, and
the README part of B7 are fixed, one commit each, with tests in `tests/test_recall.py`
(`python3 -m unittest discover -s tests`).

## Details

- **Tests (O1, started):** each test runs `bin/recall` against a fresh temporary git store via `MEMORY_DIR`;
  pure functions are tested by importing the script. Front matter has a round-trip property test and a test
  that parses generated front matter with Ruby's `YAML.safe_load`.
- **Defect 1:** `tree --no-engrams` hangs a thought below an engram under the engram's source thought.
- **Defect 2:** topology commands stage (build and validate) their thought before touching the filesystem;
  `engram move` writes its thought only after the renames succeed, and undoes partial moves.
- **Defect 3:** a summary's digest covers each source's derived status and open-question keys. The one current
  summary was refreshed as a new version because its old digest no longer matched.
- **Defect 4 and B2 (tool):** front matter lists and comments are parsed quote-aware; values YAML would misread
  (`: `, leading indicators, booleans, null, numbers, dates) are quoted when written.
- **Defect 6:** `engram new` requires `--body`.
- **Defect 7:** `check` errors on `.md` files without an `id`, duplicate IDs, missing required fields,
  malformed `created`, and non-UUIDv7 IDs.
- **Defect 9:** `refresh --force|--body` requires IDs; the body is read once.
- **Defect 10:** unknown commands are reported; the command list is derived from the parser.
- **Defect 11:** stale "revision" wording fixed; engram commands accept only settable statuses.
- **B7:** `index` splits topic READMEs at any `<!-- generated below by … -->` marker.

Also: `.gitignore` for Python caches and editor swap files.
