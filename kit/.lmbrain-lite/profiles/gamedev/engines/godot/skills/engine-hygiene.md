---
id: SKILL-GODOT-HYGIENE
source: kit
title: "Keep the Godot environment clean"
status: active
kind: verification
risk: low
applies_to: ["godot"]
commands: []
updated: 2026-12-18
tags: ["hygiene", "godot"]
---
# Keep the Godot environment clean
## Purpose
Prevent import noise and interference with the operator.
## When to use
Use this skill before commits and editor recovery.
## Procedure
Keep `.godot/` caches, unintended `.import` changes and generated export files out of commits. Do not import or reload scripts while the operator plays. Close the editor for an export that needs exclusive access. After a bridge crash, restart the bridge and confirm its connection before more commands.
## Expected output
Commits contain intended changes and the editor connection is stable.
## Failure handling
Separate accidental changes and record unresolved editor failures.
