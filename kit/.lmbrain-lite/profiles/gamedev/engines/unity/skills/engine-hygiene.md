---
id: SKILL-UNITY-HYGIENE
source: kit
title: "Keep the Unity environment clean"
status: active
kind: verification
risk: low
applies_to: ["unity"]
commands: []
updated: 2026-12-18
tags: ["hygiene", "unity"]
---
# Keep the Unity environment clean
## Purpose
Prevent editor noise and interference with the operator.
## When to use
Use this skill before commits and editor recovery.
## Procedure
Keep unintended material changes, ProjectSettings changes and InputManager.asset changes out of commits. Do not compile while the operator plays. Close the editor for batch builds. After a bridge crash, restart the Unity MCP bridge and confirm its connection before more commands.
## Expected output
Commits contain intended changes and the editor connection is stable.
## Failure handling
Separate accidental changes and record unresolved editor failures.
