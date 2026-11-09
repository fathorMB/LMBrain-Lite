# LMBrain Lite — Blueprint

Decisions taken on 2026-09-04. This file is the contract for the Lite kit and app.

## Purpose

A slim version of LMBrain for projects run by **one lead agent** that may hand bounded implementation work to cheaper sub-agents, always through the operator (#17).
Work management stops at the Roadmap. No specs, reviews, debts, decisions, agent profiles, verification gates.

## Kit: `.lmbrain-lite/`

```
.lmbrain-lite/
  AGENT.md            rules for the lead agent (any harness)
  WRITING.md          mandatory writing rules (ASD-STE100) for all agents (0.2.3)
  OPERATOR.md         human guide
  PROJECT.md          what the project is
  ROADMAP.md          GENERATED index of milestones (rewritten on every mutation)
  milestones/
    M-01.md           source of truth: frontmatter + task checklist
  LOG.md              append-only, one line per action, `by:` field (created on first write)
  NOTE.md             one short free note from the agent (shown in Pulse)
  knowledge/          wiki
  memory/             evidence-backed records about external repositories
  skills/             SKILL-* runbooks (flat, read-only for the app)
  design/             HTML mockups
  reports/lmbrain-kit-feedback.md
  templates/          milestone.md, skill.md, lead-bootstrap-prompt.md, subagent-brief.md, ...
  subagents/          SA-NN.md sub-agent requests (written by the sidecar, transitioned by the app)
  mcp/README.md       registration and tool list
  HARNESSES.json
  VERSION
```

Dreams are written by `dream_capture` under `dreams/captured/` on demand.

### Milestone statuses
`proposed -> approved -> active -> done` (plus `dropped`; `active -> approved` parks, `done -> active` reopens).
Only the operator moves `proposed -> approved` (app button, or `by: operator`). The agent moves the rest.
One `active` milestone at a time is the rule; more than one raises a warning diagnostic.

### Milestone file (`milestones/M-NN.md`)
```
---
id: M-01
title: Short title
status: proposed
priority: 1
created: YYYY-MM-DD
updated: YYYY-MM-DD
---
# M-01 — Short title

## Outcome
...

## Tasks
- [ ] T-01 Open task
- [x] T-02 Done task
- [!] T-03 Blocked task — reason

## Notes
```
Progress = done / total. `[!]` counts as open and is highlighted in Pulse.

### LOG.md line format
```
2026-09-04T10:22 | by:lead | M-01/T-02 | task | done — Short task title
2026-09-04T10:40 | by:sub:tests | M-01 | test | ran vitest, 3 failures fixed
```
`by` is `lead`, `sub:<name>`, or `operator`. Target is `M-NN`, `M-NN/T-NN`, or `-`.

## MCP tools (`lmbrain-lite-mcp`)

| Tool | Does |
| --- | --- |
| `lite_digest` | Read first: milestones with progress, active milestone, open/blocked tasks, last 20 log lines, note, diagnostics |
| `lite_roadmap` | Every milestone with full tasks |
| `lite_log_read` | Newest log lines (`limit`) |
| `lite_memory_list` / `_get` | Read project-memory summaries or one full record |
| `lite_memory_remember` / `_archive` | Lead-only, evidence-backed memory mutation; external repositories are read-only |
| `lite_milestone_create` | New `proposed` milestone with tasks; regenerates ROADMAP.md; logs |
| `lite_milestone_status` | Status transition; `approved` requires `by: operator` |
| `lite_milestones_reorder` | Rewrites priorities |
| `lite_task_add` | Appends a task |
| `lite_task_set` | open / done / blocked (+reason); writes file and log together |
| `lite_log` | Free log line |
| `lite_note_set` | Replaces NOTE.md (max 2000 chars; empty clears) |
| `lite_subagent_request` | Writes a `pending` request under `subagents/`; the app dispatches, the operator approves |
| `lite_subagent_list` | Every request with its state, session, model, and decline reason |
| `dream_capture`, `lmbrain_feedback_*`, `harness_*` | Inherited from LMBrain |

Files stay the source of truth. The agent may still edit them by hand, except `ROADMAP.md`.

### Writing contract (0.2.3)

The agents talk to the operator in Italian or English (the language of the last message from the operator). All brain text, code, comments, documentation, commits and pull requests are in ASD-STE100 Simplified Technical English. The contract is in `WRITING.md` and in rule 0 of `AGENT.md`. The digest carries it as `writing_rules`, the seeded sub-agent brief and the `AGENTS.md` block repeat it, and each free-text parameter of a writing tool says it.

`lmbrain-core::writing` checks the mechanical rules: sentence length (25 words, 20 for task lines and instructions), paragraph length (6 sentences), a passive-voice hint, and text that is not English. Each writing tool runs the check after the write and adds `writing_warnings` to its result. The check never stops a write.

### Taking over an LMBrain standard project (#23)

The two kits are not versions of one another, so this is a translation, not a kit migration. Opening a repository with `.lmbrain/` and no `.lmbrain-lite/` offers **Take over as a Lite project** instead of a bare initialize, with an inventory first: milestones in the standard `ROADMAP.md`, specs per state, the families carried as files (`knowledge/`, `skills/`, `design/`, `reports/`), and, stated just as plainly, what has **no destination in Lite**: reviews, debts, decisions, agent profiles and proposals, handoffs, MCP specs and proposals, the contract material and the root documents.

The mechanical pass (`takeover_standard_project`) initializes `.lmbrain-lite/` from the bundled kit and records the kit baseline, carries the four families (the kit's own README files are kept), registers the sidecar in `.mcp.json`, and rewrites the `<!-- lmbrain:begin -->` block in `AGENTS.md` to point at the Lite contract. Nothing else is written, and nothing under `.lmbrain/`: it stays byte-for-byte as an archive. The take-over is refused once `.lmbrain-lite/` exists, so it never runs twice over its own output.

The semantic pass is the agent's: Pulse offers a Lite-specific take-over prompt (`templates/takeover-prompt.md`) while the Lite roadmap is empty. It drives the agent through the `lite_*` tools, one milestone per standard milestone, tasks from each non-discarded spec's own content, `STATUS.md` compressed into the note, and either a distillation into `knowledge/` or an explicit "left behind" for every family Lite has no home for. It must never invent work with no source, and must report what it left behind. `AGENT.md` states that `.lmbrain/` is legacy and read-only.

### Sub-agent dispatch (#17)

The lead requests; the app dispatches; the operator approves. No IPC channel from the sidecar to the app: a request is a file under `.lmbrain-lite/subagents/`, seen by the watcher like any other kit file.

- Request file `SA-NN.md`: frontmatter `id`, `task`, `title`, `name`, `tier`, `state`, `files`, plus what the app writes back (`queued`, `session_id`, `host`, `model`, `declined_reason`, `closed_reason`); body `## Brief` and `## Done when`.
- `tier` is a closed enum, not a model: `implementation` → Sonnet, `mechanical` and `research` → Haiku. The operator may override on the card; **no sub-agent ever runs on Opus**, and no model string supplied by an agent reaches a process (`ClaudeModel` is a closed set in the app).
- States: `pending → dispatched | declined | closed`, `dispatched → closed`. Only the app writes transitions. Dispatch opens a native Claude session labelled `sub:<name>`, with `--model <alias>` and `LMBRAIN_SUBAGENT=<id>` in its environment; the sidecar refuses `lite_subagent_request` under that variable, so dispatch is one level deep.
- The brief is seeded through `session_write` as one bracketed paste.
- A concurrency cap (default 2, Settings → General) counts running dispatched sessions. A confirmed dispatch above it stays `pending` and `queued`; the app opens it when a session exits or is closed. Leaving the workspace kills sessions like any other and closes their requests; a workspace open closes stale `dispatched` requests and un-queues queued ones without opening anything.
- `--model` is also offered to the operator for their own native session in **New session**; that session may run on any model.
- Worktrees (#18): the dispatch card offers "in a dedicated worktree", an explicit choice; the app runs `git worktree add -b agent/<task-id>-<slug>` in `<repo parent>/<repo name>-worktrees/<slug>`, outside the working tree, and dispatches into it. The request records `worktree`, and a rework lands in the same one. A session in a worktree gets `.mcp.json` written in the worktree with `--root` pinned to the main tree: `lite_*` calls land in the one project state, the watcher keeps following the main tree, and the worktree's own `.lmbrain-lite/` is a stale copy the tools never write. Repository gains Create, Remove (refused on a dirty tree or a live session, naming which) and Prune (only when git reports something prunable); every target resolves through git's registry.
- Rework (#22): every native session starts under `--session-id <uuid>` (the LMBrain id); the request records `host_session_id`. A request with `rework_of` goes back to the same sub-agent by the cheapest route: `live` (written into the running session), `resumed` (`claude --resume <id>`), or `fresh` (new session told the brief, the feedback and the prior log; `context_reused: false` in the file, on the card and in `lite_subagent_list`). A sub-agent that logs `kind: report` is marked `awaiting_review` and stays open until closed.

## App pages

Pulse · Sessions · Wiki · Project Memory · Graph · Roadmap · Dream Journal · Kit Feedback · Design · MCP · Repository · Environment · Skills

- **Code Index** (0.2.3) is a card on **Environment**, with a chip on Pulse and a switch in Settings. The app finds the installed tokensave (configured path, `PATH`, usual install locations), runs `init` with no TTY, merges the brain scope into `.tokensave/config.json`, syncs, and writes the owned `tokensave` entry in each `.mcp.json`. When the binary is missing, the card shows the install commands. See `docs/agent-hosts.md`.
- **Pulse** is computed from files (`build_digest`): active milestone, progress bar, blocked tasks, last log lines, agent note, diagnostics.
- **Roadmap** shows milestones and tasks. Operator actions: `approve_milestone`, `reorder_milestones`. Nothing else.
- **Project Memory** shows read-only records about inspected external Git repositories. The lead may write an evidence-backed encounter during authorized work; it never scans for repositories or modifies an external checkout.
- **Sessions** also shows the lead's sub-agent requests with Dispatch and Decline.
- Sub-agents appear through the `by:` field in the log and through their request files.
- **Insights** (#21) answers one question from the log: how is the work actually going over time. Computed in Rust by `get_insights` (`lmbrain-core/src/insights.rs`, one pass over the log and the milestones): activity per day by actor, milestone lead time (from `created` to the logged `status` transition to done; the `updated` date stands in at lower confidence; no usable date means excluded and counted), what is stuck (blocked tasks, active milestones by idle time, stalled past 21 days), actor split, cadence facts (time since the last entry, the longest gap). Delegation (#17) and worktree (#18) sections appear only when their data exists. A reliability footer names every exclusion; every ratio states its denominator; an unknown is never drawn as a zero; a section with too little history says so. Charts are hand-rolled SVG on the `lt-*` primitives; nothing is fetched, stored, scored or forecast.
- **Browser** (#16) mirrors the agent's Chromium when the harness manifest declares `browser_mcp` in `app-hosted` mode: the app launches the Playwright-provisioned Chromium on a loopback CDP port in a throwaway profile, hands the endpoint to the session as `LMBRAIN_BROWSER_CDP` (the derived `.mcp.json` entry references `${LMBRAIN_BROWSER_CDP}`; the value is never in a file), and paints its screencast on a canvas. Read-only; no input is forwarded. The sidecar has no browser tools: it is file-only with no channel to the app, and a Tauri webview is not agent-grade.

### Tauri commands (Lite-specific)
`get_pulse_data`, `get_workspace_snapshot`, `get_roadmap`, `get_project_log`, `approve_milestone`, `reorder_milestones`, `get_dreams`, `get_kit_feedback`, `get_skills`, `get_project_statistics`, `get_diagnostics`, `get_wiki_tree`, `get_wiki_page`, `get_wikilink_index`, `search_content`, `subagent_list`, `subagent_dispatch`, `subagent_decline`, `subagent_close`, `get_subagent_settings`, `set_subagent_max_concurrent`, `browser_status`, `browser_start`, `browser_stop` (events `browser-status`, `browser-frame`), `get_insights`, `takeover_standard_project`, `get_code_index_status`, `get_code_index_settings`, `code_index_check_again`, `code_index_sync`, `code_index_rebuild`, `set_code_index_enabled`, `set_tokensave_bin` (event `code-index-status`), plus the inherited workspace/session/harness/git/design commands.

## Visual direction

Dark base, glass panels, single cyan accent. Thin line draws the card border on hover.
Slow-moving dot grid in the background. Animated progress fills. Page transitions under 300 ms.
Light theme optional later.

## Status (2026-09-04)

Done and tested (184 Rust tests green):
1. Repo copied from LMBrain; specs/reviews/debts/decisions/agents/verification/wayfinder/branching/kit-migration removed.
2. `lmbrain-core`: `lite` module (milestones, tasks, log, note, digest), diagnostics, dreams, kit feedback, harness manifest.
3. `lmbrain-lite-mcp` sidecar with the tools above.
4. Tauri backend commands rewritten; `src/types/generated.ts` regenerated.
5. Kit `kit/.lmbrain-lite/` written; smoke-tested through the sidecar.

6. React frontend rebuilt on the new design (2026-09-04): shell with dot grid, sidebar (12 pages + Settings + Leave), picker (recent capped at 5), Pulse, Roadmap (approve/reorder), Graph (force-directed wikilink map), Settings, MCP, Skills, Environment; Sessions/Wiki/Repository/Design/Dreams/Feedback inherited and re-themed. `pnpm lint`, `tsc`, 148 vitest tests and `vite build` are green. Dev-only mock: `http://localhost:5173/?mock`.

Next:
7. Kit upgrade/migration tooling (dropped from LMBrain; add back when the kit changes shape).
8. Wiki: fold the prototype's right rail (TOC, links out, linked from) into WikiPageContent.
9. Light theme (planned, off by default).
