+++
id = "01a245b0-60af-7724-b50d-ecb10f6b9840"
title = "A superseded resolution is withdrawn: its question reopens and can be resolved again"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:f47f27ef-946c-4f85-aa0c-777d8ceafe04"
created = 2026-12-05T04:11:56-06:00
formed_from = ["01a245b0-607b-7649-ac6a-a7a819abaa0e"]
tags = ["questions", "supersession"]
+++

# A superseded resolution is withdrawn: its question reopens and can be resolved again

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

Superseding a resolution thought now withdraws it. The question it answered counts as open again, `geniza
resolve` accepts it, and `questions`/`show` say why it is open: `↺ reopened: resolution d4ad9d2e superseded by
5b8bfeca`. Before this, `fa42a153#c22206` still showed as resolved by the superseded `d4ad9d2e`, and `resolve`
refused it as "already resolved", so the correction in `5b8bfeca` couldn't take effect.

## Details

- **Derived, not recorded:** `Store::derive` already computes supersession before resolutions; resolution thoughts
  that have a superseder go into `Store::withdrawn` instead of `Store::resolutions`. Every reader of resolutions
  (`status`, `questions`, `show`, `INDEX.md`, `resolve`) follows without further changes. No file is edited.
- **Chosen over `resolve --supersedes`:** the TODO offered either. Reopening on supersession makes any correction
  (a `note` like `5b8bfeca`, or a new resolution) take effect, and keeps "who answers the question now" a separate,
  explicit `resolve` act. A resolution that supersedes another still counts, since it is itself current.
- **History stays visible:** `Question::withdrawn` lists the superseded resolutions; `--json` output of
  `questions` and `show` adds `withdrawn`. The reopened line appears only while no current resolution exists.
- Test: `store::tests::derived_links_supersession_status_and_resolutions` covers a resolution superseded by a note.
