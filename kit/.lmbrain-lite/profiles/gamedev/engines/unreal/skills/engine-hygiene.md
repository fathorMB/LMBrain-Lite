---
id: SKILL-UNREAL-HYGIENE
source: kit
title: "Keep the Unreal environment clean"
status: active
kind: verification
risk: low
applies_to: ["unreal"]
commands: []
updated: 2026-12-18
tags: ["hygiene", "unreal"]
---
# Keep the Unreal environment clean

## Purpose

Prevent generated files, binary conflicts and interference with the operator.

## When to use

Use this skill before commits, builds and editor recovery.

## Procedure

1. Keep `Binaries/`, `Intermediate/`, `Saved/` and `DerivedDataCache/` out of git. Add the lines of `templates/unreal.gitignore` to the `.gitignore` at the root of the project. Do this also for each plugin in `Plugins/`.
2. Keep `.uasset` and `.umap` files in Git LFS. Add the lines of `templates/unreal.gitattributes` to the `.gitattributes` at the root of the project.
3. Do not merge `.uasset` or `.umap` files. They are binary. Lock them before a change when the team uses LFS locks. Resolve a conflict with the operator: keep one version.
4. Do not compile C++ or use Live Coding while the operator plays in the editor.
5. Close the editor before a packaged or command-line build when the build needs it.
6. After an editor or bridge crash, restart the Unreal MCP bridge and confirm its connection before more commands.

## Expected output

Commits contain intended changes, binary assets are in LFS and the editor connection is stable.

## Failure handling

Separate accidental changes. Record unresolved editor failures and binary conflicts.
