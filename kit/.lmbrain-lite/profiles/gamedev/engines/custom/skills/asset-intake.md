---
id: SKILL-CUSTOM-ASSETS
source: kit
title: "Check custom engine asset intake"
status: active
kind: verification
risk: low
applies_to: ["custom"]
commands: []
updated: 2026-12-18
tags: ["assets", "custom"]
---
# Check custom engine asset intake
## Purpose
Accept assets that fit the game and replace placeholders.
## When to use
Use this skill for each imported asset.
## Procedure
Record the engine axes and origin, including reversed axes. Use +Z front, Y up and origin on the floor unless the game design says otherwise. Compare scale with a reference. Render front, side and angle views against the generator preview. Check the triangle budget for the asset class in `budgets.json`. A texture, a material or a sound has no mesh. Declare its class with `lite_perf_budget_set`, key `triangles`, the `asset_class` and `mesh: false`. Do not set a false triangle budget. Replace placeholders.
Record each asset with `lite_asset_set`: class, source, generator, prompt, preview, triangles, licence, cost and status.
Set the asset to `in-review` when it is ready. Only the operator approves or rejects it on the Assets page.
Read the `asset-review` log line of a rejected asset before you change it.
## Expected output
The asset has the correct axes, scale, appearance and budget.
## Failure handling
Correct an asset that differs from its preview or budget, or set it to `rejected` with a note.
