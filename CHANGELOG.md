# Changelog

The desktop app, the `lmbrain-lite-mcp` sidecar, and the bundled kit share one version. Kit-only changes are also listed in `kit/.lmbrain-lite/CHANGELOG.md`.

## 0.1.1 — 2026-09-04

First published release.

### App
- Dark glass theme with a cyan accent, animated dot grid, and a custom title bar.
- Pages: Pulse, Sessions, Wiki, Graph, Roadmap, Dream Journal, Kit Feedback, Design, MCP, Repository, Environment, Skills, Settings.
- Roadmap: approve a proposed milestone and reorder priorities. Everything else stays with the agent.
- Graph: force-directed map of the project documents and their wikilinks.
- Workspace picker shows the last five workspaces; older ones stay remembered.
- Pi integration runs in the background with a timeout; it never blocks opening a workspace.

### MCP (`lmbrain-lite-mcp`)
- `lite_digest`, `lite_roadmap`, `lite_log_read`, `lite_milestone_create`, `lite_milestone_status`, `lite_milestones_reorder`, `lite_task_add`, `lite_task_set`, `lite_log`, `lite_note_set`.
- Inherited: `dream_capture`, `lmbrain_feedback_*`, `harness_*`.
- Registered as `lmbrain-lite` for Claude Code, Codex, Pi, and Antigravity.

### Kit (0.1.1)
- `.lmbrain-lite/` with `AGENT.md`, `OPERATOR.md`, `PROJECT.md`, generated `ROADMAP.md`, `milestones/`, `LOG.md`, `NOTE.md`, `knowledge/`, `skills/`, `design/`, `reports/`, `templates/`.
