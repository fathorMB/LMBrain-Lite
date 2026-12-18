---
id: SKILL-GODOT-CAPTURE
source: kit
title: "Capture Godot game views"
status: active
kind: procedure
risk: low
applies_to: ["godot"]
commands: []
updated: 2026-12-18
tags: ["capture", "godot"]
---
# Capture Godot game views
## Purpose
Get a complete and repeatable game view.
## When to use
Use this skill for each visual review in Godot.
## Procedure
Use the launch command in `scenes.md` and the camera poses in `look/shots.json`. Run tour scripts such as `godot -s tour.gd` with a window, not headless. Capture the game window with world content, post-processing and HUD. Slow time for short effects. Use the fixed resolution and seed in the shot record. Use an installed Godot MCP server when the host provides it.
## Expected output
Fresh captures contain all content that the operator must judge.
## Failure handling
Do not use a headless tour for a visual result. Correct the launch or capture procedure and repeat it.
