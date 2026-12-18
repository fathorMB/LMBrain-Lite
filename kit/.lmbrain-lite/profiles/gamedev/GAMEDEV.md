# Gamedev profile

Use this contract when `PROFILE.json` has `profile: gamedev`.

## Sources of truth

- `knowledge/game-design.md`: game decisions. Mark operator decisions with `(operator)` and agent proposals with `(proposed)`.
- `look/ART-DIRECTION.md`: the visual target and its limits.
- `look/references/`: reference pictures approved by the operator.
- `look/shots.json`: the camera shots for visual checks.
- `look/approved/`: accepted looks. Never change them without an operator decision.
- `look/checklist.md`: visual defect classes for this project.
- `scenes.md`: test scenes, their purpose and their launch commands.
- `budgets.json`: the reference machine and the performance limits.
- `assets/manifest.json`: source, licence, cost and status of each asset.

Keep captures of a milestone in `look/captures/M-NN/`. Git ignores these captures. Track the accepted pictures and values in `look/approved/`.

## Work rules

Read the game design and art direction before a visual task. Use the shot list instead of choosing only convenient views. Record what you did not verify. Keep project-specific procedures in `skills/` and new visual defect classes in `look/checklist.md`.

The selected engine provides `capture-<engine>`, `game-harness`, `engine-hygiene`, `asset-intake`, `perf-measure` and `spatial-sanity` skills. The launch command in `scenes.md` is the entry point for the harness and the checks. Use the Unity or Godot MCP server when the host provides it. A custom engine needs an MCP or CLI controller.

## Sensory tasks and review

Give a task the kind `look`, `feel` or `audio` when its result needs sensory evidence. Write `- [ ] T-03 [look] Roof detail`, or give `kind` to `lite_task_add`. A task title in `lite_milestone_create` can start with `[look]`, `[feel]` or `[audio]`.

For each sensory task, follow `skills/visual-review.md`. Capture fresh evidence after the last change. An independent critic in a clean context examines the pictures one defect class at a time. The lead triages each finding and searches all scenes for each new class. Motion that the agent cannot judge stays unverified.

Call `lite_look_review` to store the complete record in `look/reviews/`. Only the lead can close a sensory task, with the returned `review_id`. Without a valid review of the same milestone and task, `lite_task_set` refuses `done` and does not change the milestone file.

After all tasks and project checks are complete, set the milestone to `review`. A milestone with sensory tasks cannot go directly from `active` to `done`. Only the operator accepts the review or returns the milestone to active with change notes. On acceptance, the captures of its reviews go to `look/approved/M-NN/`.

The Visual review page shows each capture with its reference, previous capture and approved look. The operator can compare pictures, inspect native resolution and add pin annotations. Request changes makes one task for each annotation. The task keeps the picture path and pin coordinates.
