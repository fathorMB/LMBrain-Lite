---
id: SKILL-CUSTOM-HYGIENE
source: kit
title: "Keep the custom engine environment clean"
status: active
kind: verification
risk: low
applies_to: ["custom"]
commands: []
updated: 2026-12-18
tags: ["hygiene", "custom"]
---
# Keep the custom engine environment clean
## Purpose
Prevent generated noise and interference with the operator.
## When to use
Use this skill before commits and controller recovery.
## Procedure
List engine caches, generated maps and temporary captures that must stay out of commits. Do not rebuild or restart the game while the operator plays. After a controller crash, restart its MCP server or CLI bridge and confirm the connection before more commands.
## Expected output
Commits contain intended changes and the controller connection is stable.
## Failure handling
Separate generated changes and record unresolved controller failures.
