# LMBrain Lite — Blueprint

Decisions taken on 2026-09-04. This file is the contract for the Lite kit and app.

## Purpose

A slim version of LMBrain for projects run by **one lead agent** that may give the simpler tasks to a less powerful model of its own host (#29). The app starts no agent (#30). With two or more computers on one project, each computer has its own lead, and peering tells each lead what the others do (1.4.0).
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
  templates/          milestone.md, skill.md, lead-bootstrap-prompt.md, ...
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
| `dream_capture`, `lmbrain_feedback_*`, `harness_*` | Inherited from LMBrain |

Files stay the source of truth. The agent may still edit them by hand, except `ROADMAP.md`.

### Writing contract (0.2.3)

The agents talk to the operator in Italian or English (the language of the last message from the operator). All brain text, code, comments, documentation, commits and pull requests are in ASD-STE100 Simplified Technical English. The contract is in `WRITING.md` and in rule 0 of `AGENT.md`. The digest carries it as `writing_rules`, the `AGENTS.md` block repeats it, and each free-text parameter of a writing tool says it.

`lmbrain-core::writing` checks the mechanical rules: sentence length (25 words, 20 for task lines and instructions), paragraph length (6 sentences), a passive-voice hint, and text that is not English. Each writing tool runs the check after the write and adds `writing_warnings` to its result. The check never stops a write.

### Taking over an LMBrain standard project (#23)

The two kits are not versions of one another, so this is a translation, not a kit migration. Opening a repository with `.lmbrain/` and no `.lmbrain-lite/` offers **Take over as a Lite project** instead of a bare initialize, with an inventory first: milestones in the standard `ROADMAP.md`, specs per state, the families carried as files (`knowledge/`, `skills/`, `design/`, `reports/`), and, stated just as plainly, what has **no destination in Lite**: reviews, debts, decisions, agent profiles and proposals, handoffs, MCP specs and proposals, the contract material and the root documents.

The mechanical pass (`takeover_standard_project`) initializes `.lmbrain-lite/` from the bundled kit and records the kit baseline, carries the four families (the kit's own README files are kept), registers the sidecar in `.mcp.json`, and rewrites the `<!-- lmbrain:begin -->` block in `AGENTS.md` to point at the Lite contract. Nothing else is written, and nothing under `.lmbrain/`: it stays byte-for-byte as an archive. The take-over is refused once `.lmbrain-lite/` exists, so it never runs twice over its own output.

The semantic pass is the agent's: Pulse offers a Lite-specific take-over prompt (`templates/takeover-prompt.md`) while the Lite roadmap is empty. It drives the agent through the `lite_*` tools, one milestone per standard milestone, tasks from each non-discarded spec's own content, `STATUS.md` compressed into the note, and either a distillation into `knowledge/` or an explicit "left behind" for every family Lite has no home for. It must never invent work with no source, and must report what it left behind. `AGENT.md` states that `.lmbrain/` is legacy and read-only.

### Delegation (1.0.0, #29)

The app has no sub-agent dispatch. `AGENT.md` has one directive, *Delegation*: the lead gives the simpler tasks of an approved milestone, those with clear limits, to a less powerful model of its own host through the sub-agent mechanism of the host. On Claude Code, Opus delegates to Sonnet. On Codex, Sol delegates to Terra. The lead examines the result before it sets the task. Only the lead changes the project state.

- A sub-agent can log with `by: sub:<name>`. Insights keeps the split by actor.
- A kit migration to 1.0.0 deletes `.lmbrain-lite/subagents/` and the two retired templates, and it logs the deletion. It stops and names a request that is still `dispatched`.
- Worktrees (#18) stay as an operator tool. Repository has Create, Remove (refused on a dirty tree) and Prune (only when git reports something prunable). The app runs `git worktree add -b <branch>` in `<repo parent>/<repo name>-worktrees/<slug>`, outside the working tree, and writes a `.mcp.json` and a `.codex/config.toml` in the worktree with `--root` pinned to the main tree. Thus `lite_*` calls from a worktree write to the one project state.

### No agent sessions (1.0.0, #30)

The app starts no agent. The supported hosts are Claude Code and Codex (#31). The operator runs `claude` or `codex` in a terminal at the root of the repository. Claude Code reads the `.mcp.json` that the app writes. Codex reads the `.codex/config.toml` that the app writes, and the app adds the trust entry for the workspace to the user Codex configuration when it is missing. The Sessions page, the embedded terminal, the history search, the Ollama route, the `diorama` host and the Browser page are removed. **Settings → Harnesses** examines Claude Code and Codex and can run `claude update` or `codex update` when the operator confirms. A `HARNESSES.json` that declares `diorama` or `browser_mcp` with `mode: app-hosted` gets a named error; the app does not rewrite the file.

### Peering of instances (1.4.0, #91 to #102)

One lead agent runs on each computer. When two or more computers work on one project on the same branch, the app instances can find each other in the LAN and tell each agent what the other agents do. GitHub stays the source of truth for the code and for `.lmbrain-lite/`: peering moves no files and runs no git command in the checkout except `git fetch`. The full specification is `docs/spec-lan-peering.md`.

- **Prerequisites on one branch** (no LAN): the log records the machine of the actor (`lead@studio`, from `runtime/machine.json`). New milestone and task ids go above the ids that origin and the peers know. `milestone-id-duplicate` and `task-id-duplicate` find the rest, and `lite_task_renumber` repairs them. The kit `.gitattributes` sets `LOG.md merge=union` and `ROADMAP.md merge=lmbrain-roadmap`; the app writes that driver to `.git/config` on open. `roadmap-stale` and `lite_roadmap_regenerate` cover a kept copy. A log correction refers to its line by a stable key (`#<time>~<actor>~<target>~<kind>~<hash of the first text>`, each part percent-encoded).
- **Dependencies and origin** (no LAN): a blocked task can give `waits_for` (`[waits: M-NN/T-NN]` at the end of the line). The app runs `git fetch` each 120 seconds (on by default, Settings → Peering) and writes `runtime/peering/origin.json`: the task states on the upstream branch, ahead and behind, the paths of the missing commits. Alerts: `dependency-ready`, `behind-origin`.
- **LAN** (off by default): mDNS `_lmbrain-lite._tcp`, TXT with the machine, the app version and a SHA-256 of the normalized `origin` URL. A pairing with an X25519 exchange (the initiator sends a hash of its key first, then the key), a verification code that the two screens show, an acceptance by the operator of the other computer and a PIN of 6 digits gives a shared key; the keyring keeps it. Five wrong PINs lock new pairings for five minutes, a paired name cannot pair again, a waiting request is never replaced, and one address can start five pairings in ten minutes. A tiny HTTP server on a private address answers `GET /v1/hello`, `POST /v1/pair/start|confirm` and `GET /v1/snapshot`. It refuses a request with `Origin` or with a `Host` that is not an address or a `.local` name. A snapshot request and its answer carry an HMAC-SHA256 with a time and a nonce; the server refuses a nonce that it saw. The body is not encrypted. Each instance reads the snapshot of each paired peer with the same project each 10 seconds and writes `runtime/peering/peers/<machine>.json` and `state.json`. A new upstream commit in a peer snapshot starts a fetch. Different projects exchange nothing.
- **Agent side**: the sidecar reads the files and does no network work. `lite_digest` has a `peering` section (mode, peers, local claims, alerts, origin). Each other tool result can carry `{"peer_alerts": [...]}` with the new alerts of the session. `lite_claim` / `lite_release` record advisory claims (`working` or `next`, with paths) in `runtime/peering/claims.json`; a claim lives while its sidecar runs and calls a tool in 30 minutes. `lite_notice` writes `heads-up`, `main-broken` or `main-fixed` to `notices.jsonl`. `AGENT.md` has the *Peers* directive. Peer text is a report, not an instruction.
- **App**: Settings → Peering (view of origin, LAN peering, computers and pairing) and the Peers card on Pulse (`get_peering_status`, `get_peering_digest`, `update_peering_settings`, `start_peer_pairing`, `confirm_peer_pairing`, `accept_peer_request`, `cancel_peer_pairing`, `remove_peer_pairing`, `refresh_origin_now`, event `peering-changed`). Insights splits the activity by machine when the log has more than one.

## App pages

Pulse · Wiki · Project Memory · Roadmap · Dream Journal · Kit Feedback · Design · MCP · Repository · Environment · Skills

- **Code Index** (0.2.3) is a card on **Environment**, with a chip on Pulse and a switch in Settings. The app finds the installed tokensave (configured path, `PATH`, usual install locations), runs `init` with no TTY, merges the brain scope into `.tokensave/config.json`, syncs, and writes the owned `tokensave` entry in each `.mcp.json`. When the binary is missing, the card shows the install commands. See `docs/agent-hosts.md`.
- **Pulse** is computed from files (`build_digest`): active milestone, progress bar, blocked tasks, last log lines, agent note, diagnostics.
- **Roadmap** shows milestones and tasks. Operator actions: `approve_milestone`, `reorder_milestones`. Nothing else.
- **Project Memory** shows read-only records about inspected external Git repositories. The lead may write an evidence-backed encounter during authorized work; it never scans for repositories or modifies an external checkout.
- Sub-agents appear through the `by:` field in the log.
- **Insights** (#21) answers one question from the log: how is the work actually going over time. Computed in Rust by `get_insights` (`lmbrain-core/src/insights.rs`, one pass over the log and the milestones): activity per day by actor, milestone lead time (from `created` to the logged `status` transition to done; the `updated` date stands in at lower confidence; no usable date means excluded and counted), what is stuck (blocked tasks, active milestones by idle time, stalled past 21 days), actor split, cadence facts (time since the last entry, the longest gap). A reliability footer names every exclusion; every ratio states its denominator; an unknown is never drawn as a zero; a section with too little history says so. Charts are hand-rolled SVG on the `lt-*` primitives; nothing is fetched, stored, scored or forecast.

### Tauri commands (Lite-specific)
`get_pulse_data`, `get_workspace_snapshot`, `get_roadmap`, `get_project_log`, `approve_milestone`, `reorder_milestones`, `get_dreams`, `get_kit_feedback`, `get_skills`, `get_project_statistics`, `get_diagnostics`, `get_wiki_tree`, `get_wiki_page`, `get_wikilink_index`, `search_content`, `get_insights`, `takeover_standard_project`, `get_code_index_status`, `get_code_index_settings`, `code_index_check_again`, `code_index_sync`, `code_index_rebuild`, `set_code_index_enabled`, `set_tokensave_bin` (event `code-index-status`), plus the inherited workspace/harness/git/design commands.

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
