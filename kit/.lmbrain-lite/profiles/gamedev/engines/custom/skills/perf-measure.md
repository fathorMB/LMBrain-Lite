---
id: SKILL-CUSTOM-PERF
source: kit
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
Record each value with `lite_perf_record`: view, metric, percentile, value, build and machine. The tool writes it to the active milestone and compares it with the budget.
Change a budget only with `lite_perf_budget_set` and a reason. Set the reference machine only with `lite_perf_reference_set` and a reason.
## Expected output
The record contains build, quality, views and p95 against the budget. `lite_perf_record` keeps each value for the Performance page.
## Failure handling
Do not substitute development-tools timing. Record a budget failure and investigate its cause.
