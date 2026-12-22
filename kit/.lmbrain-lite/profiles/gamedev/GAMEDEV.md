# Gamedev profile

Use this contract when `PROFILE.json` has `profile: gamedev`.

## Sources of truth

- `knowledge/game-design.md`: game decisions. Mark operator decisions with `(operator)` and agent proposals with `(proposed)`.
- `look/ART-DIRECTION.md`: the visual target and its limits.
- `look/references/`: reference pictures that the operator approved. `references.json` in the same folder records each picture.
- `look/shots.json`: the camera shots for visual checks.
- `look/approved/`: accepted looks. Never change them without an operator decision.
- `look/checklist.md`: defect classes for this project, with one section for each kind of task: look, feel and audio.
- `scenes.md`: test scenes, their purpose and their launch commands.
- `scene-marker.json`: the scene that shows the state of the art. Set it only with `lite_scene_mark`.
- `budgets.json`: the reference machine, the performance limits and the history of each budget change.
- `perf/M-NN.json`: the performance measurements of each milestone.
- `assets/manifest.json`: source, licence, cost and status of each asset.

Keep captures of a milestone in `look/captures/M-NN/`. Git ignores these captures. Track the accepted pictures and values in `look/approved/`.

## Work rules

The paths in this file start at `.lmbrain-lite/`. The tools accept them, and also paths from the project root.

When two computers work on the game (see *Peers* in `AGENT.md`), claim scenes, prefabs and assets with `paths` in `lite_claim`. Git cannot merge two changes of one scene.

Read the game design and art direction before a visual task. Use the shot list instead of choosing only convenient views. Record what you did not verify. Keep project-specific procedures in `skills/` and new visual defect classes in `look/checklist.md`.

The selected engine provides `capture-<engine>`, `game-harness`, `engine-hygiene`, `asset-intake`, `perf-measure` and `spatial-sanity` skills. The launch command in `scenes.md` is the entry point for the harness and the checks. Use the Unity, Godot or Unreal MCP server when the host provides it. A custom engine needs an MCP or CLI controller.

For the engine `unreal`, the profile also adds `templates/unreal.gitignore` and `templates/unreal.gitattributes`. Add their lines to the files at the root of the project. The code analysis does not read Blueprint logic, because Blueprint assets are binary.

## Kit skills

The engine skills and `skills/visual-review.md` are kit skills. They have `source: kit` in the frontmatter. A kit migration updates a kit skill that the project did not change. It shows a changed kit skill as a local change.

Do not edit a kit skill. To adapt a procedure for the project, make a project skill with a different name, for example `skills/capture-unity-project.md`. Write the differences in the project skill. A migration never changes a project skill.

## Sensory tasks and review

Give a task the kind `look`, `feel` or `audio` when its result needs sensory evidence. Write `- [ ] T-03 [look] Roof detail`, or give `kind` to `lite_task_add`. A task title in `lite_milestone_create` can start with `[look]`, `[feel]` or `[audio]`.

For each sensory task, follow `skills/visual-review.md`. Capture fresh evidence after the last change: pictures for `look`, a video for `feel`, and a sound file or a video for `audio`. An independent critic in a clean context examines the evidence one defect class at a time, with the classes for the kind of the task. The lead triages each finding and searches all scenes for each new class. Motion that the agent cannot judge stays unverified.

Call `lite_look_review` to store the complete record in `look/reviews/`. Only the lead can close a sensory task, with the returned `review_id`. Without a valid review of the same milestone and task, `lite_task_set` refuses `done` and does not change the milestone file.

After all tasks and project checks are complete, set the milestone to `review`. A milestone with sensory tasks cannot go directly from `active` to `done`. Only the operator accepts the review or returns the milestone to active with change notes. On acceptance, the captures of its reviews go to `look/approved/M-NN/`.

The Visual review page shows each capture with its reference, previous capture and approved look. The operator can compare pictures, inspect native resolution and add pin annotations. The page plays sounds and videos, and the operator can add notes to them. Request changes makes one task for each annotation. The task keeps the path, and the pin coordinates for a picture.

## Look board

The Look board page shows the visual source of truth of the project. It has four parts: the art direction, the references, the approved looks and the checklist. Call `lite_look_board` to read the same data.

- `look/ART-DIRECTION.md`: write one `## ` heading for each part. Under `## Palette`, write each colour as `#rrggbb` on its own line, for example `- Roof clay #c27658: roof tiles`. The page shows a swatch for each colour.
- `look/references/references.json`: record each reference picture. Use the format in the next example.
- `look/approved/M-NN/`: the page shows the approved versions of each shot in order. The operator can compare two versions.
- `look/checklist.md`: write one list item for each defect class. Under `## Project classes`, write the kind and the source after each new class, for example `- Thin tree crowns (look). Source: M-12.`

```json
{
  "references": [
    {
      "file": "harbor.png",
      "note": "Roof rims stay visible against the sky.",
      "band": "street",
      "scene": "Scenes/Harbor",
      "source": "Operator photo"
    }
  ]
}
```

The operator can mark a reference as obsolete on the Look board. The app then adds `obsolete` with the reason, the author and the date to that record only. The picture stays in the folder. An obsolete reference is not valid: `lite_look_board` and the digest show it, and `lite_look_review` refuses it.

## Scenes

The Scenes page lists the rows of `scenes.md`. For each scene, it shows the purpose, the shots of `look/shots.json`, the last captures and the milestones that changed the scene.

- Write one table row for each scene or lab, with the columns `Scene`, `Purpose` and `Launch command`.
- Write the scene as in the `scene` field of `look/shots.json`. Then the page can find its shots and captures.
- Write the launch command in backticks. The command runs in the root folder of the project.

The Launch button of the page runs only the command of that row. The app does not run other commands. If the app already runs a scene, or if the Unity editor is open on the project, the operator must confirm a second instance. The page shows the output of the command.

When a scene shows the current state of the game, call `lite_scene_mark` with the scene and the reason. Only the lead sets the marker. A new marker replaces the old marker. The Scenes page and the digest show it.
## Performance

Measure performance with the `perf-measure` skill. Record each value with `lite_perf_record`: view or scene, metric, percentile, value, build and machine. The tool writes the value to `perf/M-NN.json` of the active milestone only. It never changes the record of a done milestone. When more than one milestone is active, give `milestone`.

The budget key puts the percentile before the unit: `frame_time_ms` with `p95` is `frame_time_p95_ms`. A view budget in `views` replaces the default budget for that view. A key that ends in `fps` is a minimum. Each other key is a maximum.

Change a budget only with `lite_perf_budget_set`, and give the reason. The tool keeps the change in `history` with the date, the actor and the active milestone. With `code_metric`, each measurement of a default budget also sets the code metric `<code_metric>.<view>`. Thus the Performance page and the Code analysis page show the same value.

The Performance page shows the budgets, the trend of each budget over the milestones, the budget changes and the values over budget.

## Assets

Record each asset in `assets/manifest.json` with `lite_asset_set`. Follow the `asset-intake` skill. A new asset needs `source` and `class`. The class must have a triangle budget in `budgets.json`.

Set an asset to `in-review` when it is ready for the operator. Only the operator approves or rejects it, on the Assets page. The operator note goes to the log as an `asset-review` line. Read the log before you change a rejected asset.

The Assets page shows a board with one column for each status. It marks an asset over its triangle budget and an asset without a licence.
