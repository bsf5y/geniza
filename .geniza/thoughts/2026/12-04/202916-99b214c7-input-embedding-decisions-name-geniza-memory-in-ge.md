+++
id = "01a24408-cc45-762a-8c76-3a8b99b214c7"
title = "Input: embedding decisions: name geniza, memory in .geniza/, cargo install + init, tool stays in this repo"
kind = "input"
status = "recorded"
author = "human:wes-cravens"
agent = "claude-code:2554a95d-560b-4eaa-b929-57d8f09e7fd0"
recorded_by = "ai:claude-opus-5-5"
created = 2026-12-04T20:29:16-06:00
parents = ["01a2438a-3c50-718a-992c-7aa86d998a4d"]
+++

# Input: embedding decisions: name geniza, memory in .geniza/, cargo install + init, tool stays in this repo

> Provisional: this may be elaborated, reduced, or superseded later.

Answers to the clarifying questions on embedding recall in other projects:

- Location: "We have chosen the name `geniza` for the project. So we'll rename the binary and use /.geniza as the memory directory."
- Install: Install binary + init: `cargo install --git <this repo>`, then `geniza init` scaffolds a fresh, empty store in the host project.
- Repo split: Keep together: the tool stays in cli/ here; this repo uses its own memory like any other host.
- Init scaffolding: git hooks, merge driver, agent instructions, history baseline.
