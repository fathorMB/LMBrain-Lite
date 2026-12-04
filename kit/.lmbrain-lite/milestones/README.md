# Milestones

Each milestone has one file. The ID of the milestone is the name of the file: `M-01.md`, `M-02.md`, and so on. These files are the source of truth for the roadmap. The app makes `../ROADMAP.md` from them.

Make milestones with the `lite_milestone_create` tool, or copy `../templates/milestone.md`.

## Frontmatter

```yaml
id: M-01
title: Short milestone title
status: proposed        # proposed | approved | active | waiting | done | dropped
priority: 1             # 1 = first
created: YYYY-MM-DD
updated: YYYY-MM-DD
```

Only the operator changes `proposed -> approved`, in the app. The lead changes `approved -> active -> done`. The lead can park an active milestone with `waiting` and a reason, then resume it with `active` when no other milestone is active. The tasks and progress stay in place.

## Tasks

Below the `## Tasks` heading, write one line for each task:

```
- [ ] T-01 Open task
- [x] T-02 Done task
- [!] T-03 Blocked task — the reason
- [-] T-04 Dropped task — the reason
```

The app shows the progress as `done / total`. A blocked task counts in the total. The Pulse page shows it with a highlight.

A dropped task keeps its ID. The progress and the task total omit dropped tasks. Use `lite_task_set` with `open` to reopen a dropped task.

Use `lite_task_move` to transfer an open or blocked task between distinct milestones in `proposed`, `approved`, `active`, or `waiting` status. Done and dropped milestones cannot participate. The source task is dropped with a link to the new task; blocked state and reason follow it. Repeat the same request to recover an interrupted move without adding another task.
