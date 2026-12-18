---
id: SKILL-UNREAL-HARNESS
source: kit
title: "Build the Unreal game harness"
status: active
kind: procedure
risk: low
applies_to: ["unreal"]
commands: []
updated: 2026-12-18
tags: ["harness", "unreal"]
---
# Build the Unreal game harness

## Purpose

Make the game available for repeatable tests.

## When to use

Use this skill in the first milestone and after harness failures.

## Procedure

1. Put a launch command for each test scene in `scenes.md`. Example for the editor in game mode:
   `UnrealEditor.exe "<path>/Game.uproject" /Game/Maps/TestMap -game -windowed -ResX=1920 -ResY=1080`
2. For a packaged development build, use the game executable with the map and the same resolution arguments.
3. Script the capture of the shots in `look/shots.json`. Use the Automation framework, for example a functional test or an automation test with `-ExecCmds="Automation RunTests <name>; Quit"`. A small editor or game module can also move the camera and take the screenshots.
4. Write a state dump for each shot: map, camera pose, seed, game time and the state of the actors that the shot shows.
5. Use deterministic seeds. Fix the game time for short effects.

Use the Unreal MCP server or the Unreal skills of the host when the host provides them.

## Expected output

One command starts a scene and the harness captures all shots and state.

## Failure handling

Record the failed launch or capture and repair the harness before more visual work. Do not use `-nullrhi` for a visual capture.
