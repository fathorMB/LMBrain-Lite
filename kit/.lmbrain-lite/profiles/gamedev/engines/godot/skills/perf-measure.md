---
id: SKILL-GODOT-PERF
title: "Measure Godot player performance"
status: active
kind: verification
risk: low
applies_to: ["godot"]
commands: []
updated: 2026-12-18
tags: ["performance", "godot"]
---
# Measure Godot player performance
## Purpose
Compare repeatable frame times with the project budget.
## When to use
Use this skill after a change that can affect performance.
## Procedure
Run an exported player. Use a fixed quality level and the views in `look/shots.json`. Measure frame time and calculate p95. Compare the result with `budgets.json` on the reference machine.
## Expected output
The record contains build, quality, views and p95 against the budget.
## Failure handling
Do not substitute editor frame time. Record a budget failure and investigate its cause.
