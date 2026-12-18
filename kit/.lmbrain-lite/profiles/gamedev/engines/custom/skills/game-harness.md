---
id: SKILL-CUSTOM-HARNESS
source: kit
title: "Build the custom engine harness"
status: active
kind: procedure
risk: low
applies_to: ["custom"]
commands: []
updated: 2026-12-18
tags: ["harness", "custom"]
---
# Build the custom engine harness
## Purpose
Make the game available for repeatable tests.
## When to use
Use this skill in the first milestone and after harness failures.
## Procedure
Give the engine an MCP or CLI controller. Put a launch command for each test scene in `scenes.md`. Script the shots in `look/shots.json`, a state dump and deterministic seeds. Record the capture region, controller commands and engine axis conventions.
## Expected output
One command starts a scene and the controller captures all shots and state.
## Failure handling
Record the failed launch or capture and repair the controller before visual work continues.
