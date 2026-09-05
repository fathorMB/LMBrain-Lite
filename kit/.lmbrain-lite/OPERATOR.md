# Operator Guide

This is the human entry point for LMBrain Lite in a project repository.

LMBrain Lite is for projects run by **one lead agent** that may hand bounded work to cheaper sub-agents, always through you. You talk to the lead in chat. The app shows you where the project stands. You keep two controls: **you approve milestones**, and **you dispatch or decline sub-agents**.

## First use in a new repository

1. Open the repository in LMBrain Lite and select **Initialize kit**. This copies `.lmbrain-lite/` into the repository and registers the `lmbrain-lite-mcp` tools for Claude Code.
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

## The lead asks for a sub-agent

1. The lead writes a request (task, brief, files, exit criterion, and a *tier*: implementation, mechanical, or research). It appears in **Sessions** as a card; nothing starts on its own.
2. The card shows the model the tier resolves to (Sonnet for implementation, Haiku for the rest; never Opus). Change it if you want, then **Dispatch**: a session labelled `sub:<name>` opens with the brief already in it. Or **Decline** with a reason; the lead reads it back.
3. At most two sub-agent sessions run at once (Settings → General). A dispatch above the cap waits and says so; it opens by itself when a slot frees.
4. When the sub-agent reports, the lead reviews the result. Sub-agents never change milestones, tasks, or the note.

## Reading the state

- **Pulse**: active milestone, progress, blocked tasks, the last log lines, the agent note, diagnostics.
- **Roadmap**: every milestone with its tasks. Approve and reorder here.
- **Wiki**: `knowledge/`, milestone files, skills, and root documents.
- **Sessions**: interactive Claude Code terminals, native or through a local Ollama model, and the lead's sub-agent requests.

Everything is Markdown under `.lmbrain-lite/`. Commit it with the repository so the state travels with the code.

## Safety model

- The app never starts an agent on its own. You start every session, and you dispatch every sub-agent (a confirmed dispatch may wait for a free slot, but you confirmed it).
- The app never edits milestone files except for the approve and reorder actions.
- `ROADMAP.md` is generated. Do not edit it by hand; the next tool call overwrites it.
- Agent hosts handle their own authentication and billing. LMBrain Lite stores no credentials in the kit.
