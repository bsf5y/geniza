+++
id = "01a245e5-9fc2-7036-910b-0ed8575073ea"
title = "First CI run: Linux YAML test needed require 'date'; checkout bumped to v7 for Node 24"
kind = "implementation"
status = "implemented"
author = "ai:claude-opus-5-5"
agent = "claude-code:518a5933-3d94-4252-aee6-15795bfed1cc"
created = 2026-12-05T05:10:06-06:00
formed_from = ["01a245e5-9f91-75ae-926b-725ab813b9d3"]
links = [{ rel = "refines", to = "01a245c4-cc44-7551-80ae-d3a553e2c22f" }]
+++

# First CI run: Linux YAML test needed require 'date'; checkout bumped to v7 for Node 24

> Provisional: this may be elaborated, reduced, or superseded later.

# First CI run: Linux YAML test needed require 'date'; checkout bumped to v7 for Node 24

> Provisional: this may be elaborated, reduced, or superseded later.

## Summary

The first GitHub run of the CI from `53e2c22f` (run 47512536786, `dev`) failed one test on Ubuntu and warned
on every job. Both are fixed; the fix is not yet confirmed on GitHub.

## Context

The human saw warnings in the Actions web interface and asked for the log to be inspected with `gh`.

## Details

- **Failure:** `frontmatter::tests::dump_is_valid_yaml` (test (ubuntu-latest)). The Ruby script passes
  `permitted_classes: [Date, Time]` to `YAML.safe_load` without `require 'date'`. Ruby 4 on the macOS dev machine
  loads `Date` anyway; the runner's Ruby does not, so every document came back as
  `uninitialized constant Date`. Fix: `require 'date'` in the script in `cli/src/frontmatter.rs`. Local runs
  could not have caught this; only a Linux run confirms it.
- **Warnings:** `actions/checkout@v4` targets Node.js 20, which GitHub deprecated and forces onto Node 24. All
  four uses in `.github/workflows/ci.yml` now use `actions/checkout@v7` (v5 moved to Node 24; v6 and v7 change
  credential storage and block fork-PR checkouts under `pull_request_target`/`workflow_run`, neither of which
  this workflow uses).
- The macOS arm64 queue-time notice is GitHub capacity information; no action.
