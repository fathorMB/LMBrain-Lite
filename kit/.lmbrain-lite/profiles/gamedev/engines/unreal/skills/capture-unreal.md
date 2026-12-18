---
id: SKILL-UNREAL-CAPTURE
source: kit
title: "Capture Unreal game views"
status: active
kind: procedure
risk: low
applies_to: ["unreal"]
commands: []
updated: 2026-12-18
tags: ["capture", "unreal"]
---
# Capture Unreal game views

## Purpose

Get a complete and repeatable game view for `look/shots.json`.

## When to use

Use this skill for each visual review in Unreal Engine.

## Procedure

1. Use the launch command in `scenes.md`. Start a game build, or the editor in game mode with `-game`, on the map of the shot.
2. Set the fixed resolution and seed of the shot record, for example `-ResX=1920 -ResY=1080 -windowed`.
3. Wait until level streaming and shader compilation are complete. Do not capture while the engine shows "Compiling Shaders".
4. Move the camera to each camera pose in `look/shots.json`.
5. Capture each pose with `HighResShot 1920x1080` or `Shot`, or with an automation test that takes a screenshot from the pose.
6. Capture the world content, the post-processing and the HUD. `HighResShot` does not include the HUD. Use `Shot` or an automation screenshot with UI for a HUD shot.
7. For frame strips and motion clips of a pan or a zoom, render a Sequencer sequence with Movie Render Queue.
8. Copy the pictures from `Saved/Screenshots/` to `look/captures/M-NN/`.

Use the Unreal MCP editor tools or the Unreal skills of the host when the host provides them.

## Expected output

Fresh captures contain all content that the operator must judge.

## Failure handling

Do not use a capture from a run with `-nullrhi`. That run renders nothing. Use `-nullrhi` only for functional tests. Do not use a frame with missing textures, default materials or a black screen. Correct the launch or the wait and repeat the capture.
