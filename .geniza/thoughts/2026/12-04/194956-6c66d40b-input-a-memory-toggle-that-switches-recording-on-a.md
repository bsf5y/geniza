---
id: 01a243e4-c896-705d-a1be-a9856c66d40b
aliases: []
title: "Input: a memory toggle that switches recording on and off, with a canary"
kind: input
status: recorded
author: human:wes-cravens
agent:
recorded_by: ai:claude-opus-5-5
created: 2026-12-04T19:49:56-06:00
parents: []
tags: []
---

# Input: a memory toggle that switches recording on and off, with a canary

> Provisional: this may be elaborated, reduced, or superseded later.

How could we implement a memory toggle that switches recording on/off?

(Answers to clarifying questions:) Per clone: `bin/recall memory off|on|status`, with the state in git config
(recall.recording). "We also need to include some kind of canary that periodically warns when memory is off."
When recording is off, commands that write memory refuse with a clear message.
