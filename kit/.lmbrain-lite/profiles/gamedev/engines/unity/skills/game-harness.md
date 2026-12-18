---
id: SKILL-UNITY-HARNESS
source: kit
title: "Build the Unity game harness"
status: active
kind: procedure
risk: low
applies_to: ["unity"]
commands: []
updated: 2026-12-18
tags: ["harness", "unity"]
---
# Build the Unity game harness
## Purpose
Make the game available for repeatable tests.
## When to use
Use this skill in the first milestone and after harness failures.
## Procedure
Put a launch command for each test scene in `scenes.md`. Script the shots in `look/shots.json`, a state dump and deterministic seeds. Use Unity MCP when available. Close the editor before a batch build. Do not compile while the operator plays.
## Expected output
One command starts a scene and the harness captures all shots and state.
## Failure handling
Record the failed launch or capture and repair the harness before visual work continues.
