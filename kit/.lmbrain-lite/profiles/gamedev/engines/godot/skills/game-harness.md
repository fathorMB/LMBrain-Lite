---
id: SKILL-GODOT-HARNESS
source: kit
title: "Build the Godot game harness"
status: active
kind: procedure
risk: low
applies_to: ["godot"]
commands: []
updated: 2026-12-18
tags: ["harness", "godot"]
---
# Build the Godot game harness
## Purpose
Make the game available for repeatable tests.
## When to use
Use this skill in the first milestone and after harness failures.
## Procedure
Put a launch command for each test scene in `scenes.md`. Script the shots in `look/shots.json`, a state dump and deterministic seeds. Run visual tours with a window. Use a Godot MCP server or command-line controller when available.
## Expected output
One command starts a scene and the harness captures all shots and state.
## Failure handling
Record the failed launch or capture and repair the harness before visual work continues.
