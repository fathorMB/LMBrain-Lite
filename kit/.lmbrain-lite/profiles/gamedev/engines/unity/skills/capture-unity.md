---
id: SKILL-UNITY-CAPTURE
source: kit
title: "Capture Unity game views"
status: active
kind: procedure
risk: low
applies_to: ["unity"]
commands: []
updated: 2026-12-18
tags: ["capture", "unity"]
---
# Capture Unity game views
## Purpose
Get a complete and repeatable game view.
## When to use
Use this skill for each visual review in Unity.
## Procedure
Use the launch command in `scenes.md` and the camera poses in `look/shots.json`. Capture Game view with world content, post-processing and HUD. Enable Run In Background when the editor has no focus. Slow time for short effects. Use the fixed resolution and seed in the shot record. Use the Unity MCP editor tools when the host provides them.
## Expected output
Fresh captures contain all content that the operator must judge.
## Failure handling
Do not use an editor Scene view or a blank capture. Correct the launch or capture procedure and repeat it.
