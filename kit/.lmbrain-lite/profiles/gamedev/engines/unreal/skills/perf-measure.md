---
id: SKILL-UNREAL-PERF
source: kit
title: "Measure Unreal player performance"
status: active
kind: verification
risk: low
applies_to: ["unreal"]
commands: []
updated: 2026-12-18
tags: ["performance", "unreal"]
---
# Measure Unreal player performance

## Purpose

Compare repeatable frame times with the project budget.

## When to use

Use this skill after a change that can affect performance.

## Procedure

1. Measure in a packaged development build, not in the editor. Close the editor before the build when the build needs it.
2. Use a fixed scalability level and the views in `look/shots.json`.
3. For a quick check, use `stat unit` and `stat gpu`.
4. For p95 values on the bench views, record a CSV profile with `csvprofile start` and `csvprofile stop`, or a trace for Unreal Insights.
5. Calculate the p95 frame time. Compare the result with `budgets.json` on the reference machine.

## Expected output

The record contains build, scalability level, views and p95 against the budget.

## Failure handling

Do not substitute editor frame time. Record a budget failure and investigate its cause. Change a budget only with `lite_perf_budget_set` and a reason. Set the reference machine only with `lite_perf_reference_set` and a reason.
