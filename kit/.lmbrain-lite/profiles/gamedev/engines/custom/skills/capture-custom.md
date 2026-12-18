---
id: SKILL-CUSTOM-CAPTURE
source: kit
title: "Capture custom engine views"
status: active
kind: procedure
risk: low
applies_to: ["custom"]
commands: []
updated: 2026-12-18
tags: ["capture", "custom"]
---
# Capture custom engine views
## Purpose
Get a complete and repeatable game view.
## When to use
Use this skill for each visual review in a custom engine.
## Procedure
Use the launch command in `scenes.md` and the camera poses in `look/shots.json`. Use the engine MCP or CLI controller. Capture the game with world content, post-processing and HUD at the fixed resolution in the shot record. Use 640x360 when the controller requires it. Slow time for short effects and fix the seed. If window capture is black, record the desktop region with ffmpeg. Record unusual axis directions in the harness.
## Expected output
Fresh captures contain all content that the operator must judge.
## Failure handling
Do not use a black or incomplete frame. Correct the capture method and repeat it.
