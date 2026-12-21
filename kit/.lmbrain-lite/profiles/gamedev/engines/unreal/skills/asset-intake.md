---
id: SKILL-UNREAL-ASSETS
source: kit
title: "Check Unreal asset intake"
status: active
kind: verification
risk: low
applies_to: ["unreal"]
commands: []
updated: 2026-12-18
tags: ["assets", "unreal"]
---
# Check Unreal asset intake

## Purpose

Accept assets that fit the game and replace placeholders.

## When to use

Use this skill for each imported asset.

## Procedure

1. Use the units and axes of Unreal Engine: one unit is one centimetre, Z is up and X is forward.
2. At import of FBX or glTF, convert the scale and the axes of the source tool. Check the scale against a reference mesh, for example a 180 cm character.
3. Record the origin. Put the origin on the floor unless the game design gives a different rule.
4. Record if the asset uses Nanite. Write it in `assets/manifest.json`.
5. Check the triangle budget of the asset class in `budgets.json`. Use different classes for Nanite meshes and for meshes without Nanite, for example `prop` and `prop_nanite`. A texture, a material or a sound has no mesh. Declare its class with `lite_perf_budget_set`, key `triangles`, the `asset_class` and `mesh: false`. Do not set a false triangle budget.
6. Render front, side and angle views and compare them with the preview of the generator.
7. Replace placeholders and record provenance in `assets/manifest.json`.

## Expected output

The asset has the correct axes, scale, appearance, Nanite record and budget.

## Failure handling

Reject or correct an asset that differs from its preview or budget.
