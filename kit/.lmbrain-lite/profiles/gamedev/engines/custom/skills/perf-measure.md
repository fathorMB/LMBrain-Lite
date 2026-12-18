---
id: SKILL-CUSTOM-PERF
title: "Measure custom engine player performance"
status: active
kind: verification
risk: low
applies_to: ["custom"]
commands: []
updated: 2026-12-18
tags: ["performance", "custom"]
---
# Measure custom engine player performance
## Purpose
Compare repeatable frame times with the project budget.
## When to use
Use this skill after a change that can affect performance.
## Procedure
Run a player build through its launch command. Use a fixed quality level and the views in `look/shots.json`. Measure frame time and calculate p95. Compare the result with `budgets.json` on the reference machine.
## Expected output
The record contains build, quality, views and p95 against the budget.
## Failure handling
Do not substitute development-tools timing. Record a budget failure and investigate its cause.
