+++
id = "01a2426f-4000-77bd-9f5f-37b043186e06"
title = "Resolved 89af13cc#20453e: Should the hooks (bin/hooks/*) and the merge driver switch t"
kind = "resolution"
status = "recorded"
author = "ai:claude-opus-5-5"
agent = "claude-code:66f7396a-3d0a-486a-a8c2-08a99938bb15"
created = 2026-12-04T13:01:56-06:00
parents = ["01a2423f-d02a-741f-a01f-999f703d8e1a"]
resolves = [{ item = "01a2421a-2943-7512-bdd2-3e3b89af13cc", question = "20453e" }]
+++

# Resolved 89af13cc#20453e: Should the hooks (bin/hooks/*) and the merge driver switch t

> Provisional: this may be elaborated, reduced, or superseded later.

**Q** (89af13cc#20453e): Should the hooks (bin/hooks/*) and the merge driver switch to the Rust binary, or keep calling bin/recall?

**A:** Yes: bin/recall is now a committed symlink to cli/target/release/recall, so the hooks and the merge driver run the Rust binary without changing; pre-commit and pre-push fail closed with a build hint when it is missing, post-merge warns.
