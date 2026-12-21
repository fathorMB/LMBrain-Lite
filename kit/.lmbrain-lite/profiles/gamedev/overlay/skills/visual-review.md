---
id: SKILL-GAMEDEV-VISUAL-REVIEW
source: kit
title: "Visual review"
status: active
kind: verification
risk: low
applies_to: ["unity", "godot", "unreal", "custom"]
commands: []
updated: 2026-12-18
tags: ["look", "review"]
---
# Visual review

Use this procedure for each task of kind `look`, `feel` or `audio`. A functional check, a frame rate or a statement that an object exists does not replace a review.

## 1. Capture fresh evidence

After the last change, capture every shot in `look/shots.json`. Do not select only the convenient views. Include a view from above, a view from behind, a close view and the game camera. Include day and night when the game has them. Capture the HUD at two resolutions.

Keep the captures in `look/captures/M-NN/`. The paths in this skill start at `.lmbrain-lite/`. `lite_look_review` accepts these paths, and also paths from the project root, for example `.lmbrain-lite/look/captures/M-NN/front.png`.

## 2. Prepare the evidence

Make crops at the native resolution. Enlarge the quadrants. Make brighter copies of dark scenes. Put each capture beside its reference, the approved look and the previous version when they exist.

## 3. Use an independent critic

Start a sub-agent in a clean context. Use the same model level as the lead. This is an exception to the usual delegation rule. Give the critic only:

- the prepared pictures;
- `look/ART-DIRECTION.md`;
- `look/checklist.md`.

Do not tell the critic what was implemented. Give this brief:

> This work contains defects. Find them, one class at a time.

For each class, the critic writes the defects or `no defect found`.

## 4. Triage the findings

The lead examines each defect. Fix it, create a task for it, or accept it with a reason. Record the triage.

## 5. Fix the system

For each new class of defect, search all scenes for the same class. Add the class to `look/checklist.md`. Where possible, add an invariant test for intersections, floating objects, props in water or other conditions that code can check.

## 6. Examine motion

Capture frame strips or a video of a pan and a zoom. Examine changes between frames. If you cannot judge the motion, record `motion: operator must judge`. Do not mark the motion as verified.

## 7. Record the review

Call `lite_look_review`. Give these items:

- the milestone and the task;
- the shot ids and the capture paths;
- the references;
- the result of each checklist class;
- the defects and their triage;
- the motion result;
- the items that you did not verify;
- the critic verdict.

If a review has more than one shot, set `reference` on each shot to its reference path. Always write what you did not verify.

The tool returns a `review_id` and writes one log line. Only the lead can close the task with `lite_task_set`, state `done`, and that `review_id`. A sub-agent cannot close the task.
