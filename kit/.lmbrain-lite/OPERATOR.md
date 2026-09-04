# Operator Guide

This is the human entry point for LMBrain Lite in a project repository.

LMBrain Lite is for projects run by **one coding agent** (the lead) that may spawn sub-agents. You talk to the agent in chat. The app shows you where the project stands. You keep one control: **you approve milestones**.

## First use in a new repository

1. Open the repository in LMBrain Lite and select **Initialize kit**. This copies `.lmbrain-lite/` into the repository and registers the `lmbrain-lite-mcp` tools for Claude Code, Codex, and Pi.
2. Start the lead agent from **Sessions** (or in your own terminal).
3. Give it `templates/lead-bootstrap-prompt.md`.
4. Read its report. It will have personalized `PROJECT.md` and proposed the first milestone.
5. Open **Roadmap** and approve the milestone. The agent can now work.

## I need a feature, a fix, or a change

1. Tell the agent in plain language.
2. It creates a milestone with tasks (status `proposed`) and tells you the id.
3. Approve it on the **Roadmap** page. Reorder priorities there if you want.
4. The agent works. Watch **Pulse**: progress bar, blocked tasks, latest log lines, and the agent note.

To change a task, a priority, or scope, tell the agent. The app does not edit tasks: one hand on the files avoids conflicts.

## Reading the state

- **Pulse**: active milestone, progress, blocked tasks, the last log lines, the agent note, diagnostics.
- **Roadmap**: every milestone with its tasks. Approve and reorder here.
- **Wiki**: `knowledge/`, milestone files, skills, and root documents.
- **Sessions**: interactive terminals for the agent hosts installed on this machine.

Everything is Markdown under `.lmbrain-lite/`. Commit it with the repository so the state travels with the code.

## Safety model

- The app never starts an agent on its own. You start every session.
- The app never edits milestone files except for the approve and reorder actions.
- `ROADMAP.md` is generated. Do not edit it by hand; the next tool call overwrites it.
- Agent hosts handle their own authentication and billing. LMBrain Lite stores no credentials in the kit.
