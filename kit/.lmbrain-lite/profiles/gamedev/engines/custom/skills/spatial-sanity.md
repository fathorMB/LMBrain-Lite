---
id: SKILL-CUSTOM-SPATIAL
source: kit
title: "Check custom engine scene placement"
status: active
kind: verification
risk: low
applies_to: ["custom"]
commands: []
updated: 2026-12-18
tags: ["spatial", "custom"]
---
# Check custom engine scene placement
## Purpose
Find objects with invalid positions in a built scene.
## When to use
Use this skill after each scene build.
## Procedure
Use the scene command in `scenes.md`. Inspect overlaps, objects outside rooms, floating objects and props in water. Check all rooms and the required camera views. Account for the engine axis conventions. Record each defect with its position.
## Expected output
The scene has no unexplained spatial defects.
## Failure handling
Correct each defect and repeat the scene check.
