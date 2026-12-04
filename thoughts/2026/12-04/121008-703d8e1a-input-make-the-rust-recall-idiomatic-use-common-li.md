---
id: 01a2423f-d02a-741f-a01f-999f703d8e1a
aliases: []
title: "Input: make the Rust recall idiomatic, use common libraries, retire Python"
kind: input
status: recorded
author: human:wes-cravens
agent:
recorded_by: ai:claude-opus-5-5
created: 2026-12-04T12:10:08-06:00
parents: [01a241f8-f8f1-71fa-89ff-0e6ceef87b5e]
tags: []
---

# Input: make the Rust recall idiomatic, use common libraries, retire Python

> Provisional: this may be elaborated, reduced, or superseded later.

The Rust `recall` implementation seems to have added a lot of functions like 'days_in_month', 'digits', 'parse_date' etc.  At first glance these seem like there should be common rust library functions for them already.  One justification for this might be testing infrastructure.  I just don't know.  Please give the rust implementation a quick look and see if there are implementation items that should probably be using common libraries.

Safe swaps, replace args.rs with clap, and anything else that we can use.  The rule is, we should be using idiomatic, clean and contemporary rust instead of trying to replicate the choices made in the python implementation.

The python implementation will be depricated and the Rust implementation will be the one and only reference implementation.
