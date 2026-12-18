---
id: SKILL-UNITY-ASSETS
title: "Check Unity asset intake"
status: active
kind: verification
risk: low
applies_to: ["unity"]
commands: []
updated: 2026-12-18
tags: ["assets", "unity"]
---
# Check Unity asset intake
## Purpose
Accept assets that fit the game and replace placeholders.
## When to use
Use this skill for each imported asset.
## Procedure
Record axes and origin. Use +Z front, Y up and origin on the floor unless the game design says otherwise. Compare scale with a reference. Render front, side and angle views against the generator preview. Check the triangle budget for the asset class in `budgets.json`. Replace placeholders and record provenance in `assets/manifest.json`.
## Expected output
The asset has the correct axes, scale, appearance and budget.
## Failure handling
Reject or correct an asset that differs from its preview or budget.
