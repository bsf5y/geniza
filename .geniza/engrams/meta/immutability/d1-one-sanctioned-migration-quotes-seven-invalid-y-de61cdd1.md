+++
id = "01a24185-8b03-7004-a576-df90de61cdd1"
title = "D1: one sanctioned migration quotes seven invalid YAML titles"
kind = "decision"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:8e9095e2-b64a-4e7e-8709-c09381987f39"
created = 2026-12-04T08:46:40-06:00
formed_from = ["01a24184-0035-7233-b32f-395815bcb20b", "01a24179-7cfe-76d5-9e48-d8bd4e4c5e86"]
links = [{ rel = "relates-to", to = "01a24136-ddde-72ec-9e3b-799c523ae848" }, { rel = "relates-to", to = "01a2414b-346d-735e-8564-fba5277d0712" }]
tags = ["memory", "immutability", "migration", "review"]
+++

# D1: one sanctioned migration quotes seven invalid YAML titles

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Seven memory files had a `title:` that is not valid YAML (an unquoted value containing `: `). One migration,
committed together with the D2 file renames, quoted those seven titles and changed nothing else. It is the only
sanctioned exception to immutability (review decision D1, accepted in `9dbf923a`).

## Context

The review (`277d0712`, finding B2) listed six files. A seventh, thought `03ff369f`, was written by the same bug
after the review counted; the human chose to include it (`15bcb20b`).

## Details

- **Files (by ID):** thoughts `9fbee321`, `7783b1e6`, `a00c3d73`, `57f7508f`, `7ad4cdf1`, `03ff369f`; engram
  `6b13ca41`.
- **The edit:** the `title:` line only, rewritten as `title: "<same text>"`. The parsed title is unchanged, so
  slugs, IDs, and every reference stay the same.
- **How it passed `check`:** for that one commit, `bin/recall` allowed an edit only when the file's ID was one of
  the seven and the new bytes equalled the old bytes with the title quoted. That allowance is removed by the D5
  commit, whose history baseline starts after this migration.
- **The tool fix** (quoting such values when writing) was committed earlier, so new files are valid YAML; a test
  parses generated front matter with Ruby's `YAML.safe_load`.
