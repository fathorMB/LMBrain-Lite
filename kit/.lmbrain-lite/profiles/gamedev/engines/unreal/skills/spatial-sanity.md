---
id: SKILL-UNREAL-SPATIAL
source: kit
title: "Check Unreal scene placement"
status: active
kind: verification
risk: low
applies_to: ["unreal"]
commands: []
updated: 2026-12-18
tags: ["spatial", "unreal"]
---
# Check Unreal scene placement

## Purpose

Find actors with invalid positions in a built map.

## When to use

Use this skill after each map build.

## Procedure

Use the scene command in `scenes.md`. Inspect overlaps, actors outside rooms, floating actors and props in water. Remember that Z is up. Check all rooms and the required camera views. Record each defect with its position in centimetres.

## Expected output

The map has no unexplained spatial defects.

## Failure handling

Correct each defect and repeat the map check.
