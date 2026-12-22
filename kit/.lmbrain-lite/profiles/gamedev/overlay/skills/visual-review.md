---
id: SKILL-GAMEDEV-VISUAL-REVIEW
source: kit
title: "Visual review"
status: active
kind: verification
risk: low
applies_to: ["unity", "godot", "unreal", "custom"]
commands: []
updated: 2026-12-22
tags: ["look", "review"]
---
# Visual review

Use this procedure for each task of kind `look`, `feel` or `audio`. A functional check, a frame rate or a statement that an object exists does not replace a review.

The kind of the task gives the evidence and the section of `look/checklist.md`:

| Kind | Evidence | References | Classes |
| --- | --- | --- | --- |
| `look` | Pictures. Add a video for motion. | Required | Look classes |
| `feel` | A video of the action in the game, with the input and the reaction. | Required | Feel classes |
| `audio` | A sound file, or a video when the timing with the picture is important. A picture is not necessary. | Optional | Audio classes |

The Visual review page plays `.wav`, `.mp3`, `.ogg`, `.opus`, `.flac`, `.m4a`, `.mp4` and `.webm` files. The files must be in `look/`. `lite_look_review` refuses a different format, for example `.mov`: convert the file first.

## 1. Capture fresh evidence

For a `feel` or `audio` task, record the game after the last change. Do not use only the source file of a sound: the mix and the engine settings change it. If the engine cannot record, copy the source file and write this limit in `not_verified`. Then continue with step 3.

For a `look` task, after the last change, capture every shot in `look/shots.json`. Do not select only the convenient views. Include a view from above, a view from behind, a close view and the game camera. Include day and night when the game has them. Capture the HUD at two resolutions.

Keep the captures in `look/captures/M-NN/`. The paths in this skill start at `.lmbrain-lite/`. `lite_look_review` accepts these paths, and also paths from the project root, for example `.lmbrain-lite/look/captures/M-NN/front.png`.

## 2. Prepare the evidence

Make crops at the native resolution. Enlarge the quadrants. Make brighter copies of dark scenes. Put each capture beside its reference, the approved look and the previous version when they exist.

## 3. Use an independent critic

Start a sub-agent in a clean context. Use the same model level as the lead. This is an exception to the usual delegation rule. Give the critic only:

- the prepared pictures, sounds or videos;
- `look/ART-DIRECTION.md`;
- the classes of `look/checklist.md` for the kind of the task.

Do not tell the critic what was implemented. Give this brief:

> This work contains defects. Find them, one class at a time.

For each class, the critic writes the defects or `no defect found`.

Many critics cannot hear a sound or see a video. Then give the critic data that it can read: the waveform, the peak level, the loudness, the length, or the frames of the video. For each class that the critic cannot examine, write `operator must judge`. Write the limit in `not_verified`. Do not write `no defect found` for such a class.

## 4. Triage the findings

The lead examines each defect. Fix it, create a task for it, or accept it with a reason. Record the triage.

## 5. Fix the system

For each new class of defect, search all scenes for the same class. Add the class to `look/checklist.md`. Where possible, add an invariant test for intersections, floating objects, props in water or other conditions that code can check.

## 6. Examine motion

Capture frame strips or a video of a pan and a zoom. Examine changes between frames. For an `audio` task, or if you cannot judge the motion, record `motion: operator must judge`. Do not mark the motion as verified.

## 7. Record the review

Call `lite_look_review`. Give these items:

- the milestone and the task;
- the shot ids and the paths of the evidence;
- the references: optional for an `audio` task;
- the result of each checklist class for the kind of the task;
- the defects and their triage;
- the motion result;
- the items that you did not verify;
- the critic verdict.

If a review has more than one shot, set `reference` on each shot to its reference path. Always write what you did not verify.

The tool returns a `review_id` and writes one log line. Only the lead can close the task with `lite_task_set`, state `done`, and that `review_id`. A sub-agent cannot close the task.
