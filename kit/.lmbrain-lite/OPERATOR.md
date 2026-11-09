# Operator Guide

This guide is the start point for the human operator of LMBrain Lite in a project repository.

LMBrain Lite is for projects with **one lead agent**. The lead can give jobs with clear limits to sub-agents that cost less, but only through you. You talk to the lead in the chat. The app shows the status of the project. You keep two controls: **you approve milestones**, and **you dispatch or decline sub-agents**.

## First use in a new repository

1. Open the repository in LMBrain Lite and select **Initialize kit**. The app copies `.lmbrain-lite/` into the repository. It registers the `lmbrain-lite-mcp` tools in the `.mcp.json` of the workspace. Each host that the app starts reads that file.
2. Start the lead agent from **Sessions**, or in your own terminal.
3. Give it `templates/lead-bootstrap-prompt.md`.
4. Read its report. The lead writes `PROJECT.md` for this project and proposes the first milestone.
5. Open **Roadmap** and approve the milestone. Now the agent can start the work.

## You need a feature, a fix, or a change

1. Tell the agent in simple words.
2. The agent makes a milestone with tasks (status `proposed`) and tells you the ID.
3. Approve it on the **Roadmap** page. You can also change the priorities there.
4. The agent does the work. Monitor **Pulse**: the progress bar, the blocked tasks, the last log lines, and the agent note.

To change a task, a priority, or the scope, tell the agent. The app does not edit tasks. When only one actor changes the files, there are no conflicts.

## The lead asks for a sub-agent

1. The lead writes a request: the task, the brief, the files, the exit criterion, and a *tier* (implementation, mechanical, or research). The request shows as a card in **Sessions**. Nothing starts automatically.
2. Before you confirm, the card shows the host and the model of the dispatch.
   - On Claude Code, the tier gives Sonnet for implementation and Haiku for the other tiers. It never gives Opus. You can change it.
   - On Diorama, the tier is only information. Diorama uses the engine of its own configuration. The app does not select or name that engine.
3. Select **Dispatch**: a session `sub:<name>` opens with the brief in it. Or select **Decline** and give a reason. The lead reads the reason.
4. A Diorama sub-agent always runs in a dedicated worktree. This is not a preference. The `.mcp.json` of that worktree keeps the rule that stops a sub-agent when it asks for sub-agents. The `.mcp.json` of the main tree belongs to the lead. Thus the card makes the worktree necessary. It refuses a rework when the first job ran in the main tree.
5. A maximum of two sub-agent sessions run at the same time (Settings → General). A dispatch above the limit waits and tells you. It opens automatically when a slot is free.
6. When the sub-agent reports, the lead examines the result. Sub-agents never change milestones, tasks, or the note.

## How to read the status

- **Pulse**: the active milestone, the progress, the blocked tasks, the last log lines, the agent note, and the diagnostics.
- **Roadmap**: all milestones with their tasks. Approve and change the order here.
- **Wiki**: `knowledge/`, the milestone files, the skills, and the root documents.
- **Sessions**: the agent terminals and the sub-agent requests of the lead. Claude Code runs natively or through a local Ollama model. Diorama runs with your local engine.
- **Project Memory**: read-only records about other repositories that the lead examined.
  - Say "remember this repository" to record one.
  - During approved work, the lead can record an important fact with evidence. It never changes that external repository.
  - On a different machine, the local paths can be unavailable.
- **Environment**: the Code Index and the harness manifest.

All the files are Markdown in `.lmbrain-lite/`. Commit them with the repository. Then the status moves with the code.

## Code Index

The app indexes each workspace with **tokensave**. The agents then find code and brain documents through the `tokensave` MCP server, and they read fewer files.

- The Code Index is on by default. To turn it off for one workspace, use the **Code Index** card on **Environment**. To turn it off for all workspaces, use **Settings → General**.
- The app uses the tokensave that is installed on this machine. It looks for it in this order: the path in **Settings → General**, `PATH`, then the usual install locations.
- If the app cannot find tokensave, the card shows the install commands for your platform. Install it, then select **Check again**. The app does not run installers.
- The app builds the index in the background when you open the workspace. It never runs `tokensave install`, and it does not change your global tokensave configuration.
- The index includes `knowledge/`, `milestones/`, `memory/`, `skills/`, `design/` and `PROJECT.md`. It does not include the log, the roadmap, the sessions or the templates.
- When you turn the Code Index off, the app removes only the `.mcp.json` entry that it wrote. The `.tokensave/` directory stays.
- If you wrote your own `tokensave` entry in `.mcp.json`, the app does not change it.

## Writing rules

The agents talk to you in Italian or English. All the text that they write in the brain, the code and its comments, the documentation, and the commits is in ASD-STE100 Simplified Technical English. `WRITING.md` gives the rules. When an agent writes text that does not obey the rules, the `lite_*` tools warn the agent. The agent then corrects the text.

## Agent hosts

The app starts two hosts. It does not install them, and it does not start them automatically.

- **Claude Code**, natively or through a local Ollama model. **Settings → Harnesses** examines it. When you confirm, the app can run its updater, `claude update`.
- **Diorama**, a headless harness for a local OpenAI-compatible engine. Diorama runs only natively. Its own configuration sets the engine and the model, so the app has nothing to select.

Diorama is usually in a virtual environment, and frequently it is not on `PATH`. Thus **Settings → Harnesses** has one setting for the machine: *Diorama path on this machine*. Leave it empty to find `diorama` on `PATH`.

The card shows which of the two found the executable. Thus you can see an old copy on `PATH` that hides your virtual environment. The app does not update Diorama: `pip` owns it. The row tells you this.

Before a Diorama session opens, the app runs `diorama doctor` in the workspace. If doctor finds a problem, the app does not start the session, and it shows the message of doctor. Examples: the app cannot reach the engine, the model is not set, or Diorama cannot read `.mcp.json`. You must correct these problems. You read the reason in the dialog, not in a session that is already open.

## Safety model

- The app never starts an agent automatically. You start each session, and you dispatch each sub-agent. A dispatch can wait for a free slot, but you confirmed it.
- The app edits milestone files only for the approve action and the order action.
- The app makes `ROADMAP.md`. Do not edit it: the next tool call writes it again.
- Agent hosts manage their own authentication and payments. LMBrain Lite keeps no credentials in the kit.
