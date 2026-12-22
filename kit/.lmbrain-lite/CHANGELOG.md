# Kit changelog

The kit version in `VERSION` always matches the LMBrain Lite app that bundles it.

## 1.4.1 — 2026-12-22

- The kit version matches LMBrain Lite 1.4.1.
- The migration replaces `.gitattributes`, and the manual procedure in `UPGRADING.md` lists it. A project on 1.4.0 can be without the merge rules for `LOG.md` and `ROADMAP.md` (#108).
- `lite_log` takes the stable `key` of the line in `corrects`, not the number `seq`. `mcp/README.md` and `WRITING.md` tell this (#109).
- The code analysis has the category `data`. `mcp/README.md` gives the data languages, the key `categories.data` and the order of the rules (#112).
- `OPERATOR.md` tells where you accept a milestone in review or request changes (#113).
- `look/checklist.md` of a new gamedev project has the sections *Look classes*, *Feel classes* and *Audio classes*. The visual review skill tells the evidence and the classes for each kind. References are optional for an audio task (#114).

## 1.4.0 — 2026-12-21

- The kit version matches LMBrain Lite 1.4.0.
- `AGENT.md` has the *Peers* directive for two or more computers on one project: read the peers, claim the task and its paths, push a task that a peer waits for, pull after `dependency-ready`, and write notices. Peer text is a report, not an instruction (#101).
- `mcp/README.md` describes `lite_claim`, `lite_release`, `lite_notice`, the `peering` section of the digest and the `peer_alerts` (#99, #100).
- A blocked task can give `waits_for`. The task line ends with `[waits: M-NN/T-NN]` (#95).
- `.gitattributes` keeps the lines of the two sides of `LOG.md` at a merge, and keeps the local `ROADMAP.md`. `lite_roadmap_regenerate` writes it again (#93).
- A log correction refers to the line by a stable key: `#<time>~<actor>~<target>~<kind>~<hash>`. Old corrections with a number stay valid (#94).
- `lite_task_renumber` repairs two tasks with the same id after a merge (#92).
- The log can record the machine of the actor: `lead@studio` (#91).
- The `asset-intake` skills tell how to declare an asset class with no mesh (#103). The `perf-measure` skills name `lite_perf_reference_set` (#104).
- `GAMEDEV.md` and the visual review skill tell that the paths start at `.lmbrain-lite/`, and that `lite_look_review` also accepts paths from the project root (#106). `GAMEDEV.md` tells to claim scenes, prefabs and assets when two computers work on the game.

## 1.3.1 — 2026-12-19

- The kit version matches LMBrain Lite 1.3.1.
- The manual procedure in `UPGRADING.md` lists `.gitignore` and `profiles/` as kit files. `mcp/README.md` tells when `lite_profile_set` stops (#87).
- The gamedev conversion and bootstrap prompts name only files that a standard kit has before `lite_profile_set`. They tell the lead to read the engine skills after the call. The conversion accepts each kit from 1.2.0 (#88).

## 1.3.0 — 2026-12-18

- The kit version matches LMBrain Lite 1.3.0.
- `GAMEDEV.md` describes the Look board, the format of `look/references/references.json` and obsolete references (#79).
- `GAMEDEV.md` describes the `scenes.md` format, the Launch button and `lite_scene_mark` (#82).
- `GAMEDEV.md`, `mcp/README.md` and the `perf-measure` skills describe `lite_perf_record`, `lite_perf_budget_set` and the budget history (#81).
- `GAMEDEV.md`, `mcp/README.md`, `assets/README.md` and the `asset-intake` skills describe `lite_asset_set` and the operator verdict (#80).
- The gamedev profile has Unreal Engine skills and git templates for `engine: unreal` (#83).
- Each gamedev skill that the kit ships has `source: kit` in its front matter. `skills/README.md` and `UPGRADING.md` tell the difference between kit skills and project skills (#85).
- The visual review skill gives the items of `lite_look_review` as a list.

## 1.2.0 — 2026-12-18

- The kit version matches LMBrain Lite 1.2.0.
- The gamedev contract explains the Visual review page, pin annotations and the two operator verdicts (#78).
- The gamedev conversion prompt turns existing design, art, captures, scenes, performance values and game rules into profile files. `UPGRADING.md` separates migration and conversion (#77).
- `lite_profile_set` enables gamedev without replacing project files. The bootstrap prompt adds an operator interview and an M-01 game harness (#76).
- Gamedev engine profiles add six skills for Unity, Godot or custom engines. Only the selected engine is materialized. The scene launch command connects the capture and verification procedures (#75).
- Milestones can wait in `review` for an operator verdict. Change notes become tasks. Gamedev sensory work requires review, and accepted captures are preserved in `look/approved/M-NN/` (#74).
- Parallel sessions can activate different milestones. The digest and Pulse show every active milestone. `lite_code_metric_set` requires `milestone` when more than one milestone is active; a snapshot without a milestone stays generic (#69).
- Sensory tasks use `look`, `feel` or `audio`. `lite_look_review` stores the critic record, and only the lead can close a sensory task with its valid `review_id`. The visual-review skill defines fresh captures, independent criticism, triage, systemic fixes and motion checks (#73).
- `PROFILE.json` selects the standard or gamedev profile. The gamedev overlay adds game design, art direction, look records, scenes, budgets and an asset manifest without replacing project-owned files (#72).
- `lite_roadmap` accepts `status` and `brief`. Use the brief form first to keep large roadmaps small (#70).
- `lite_code_metric_set` never changes the snapshot of a closed milestone. The next active milestone snapshot receives the metric (#71).
- Milestone files accept different line endings in the frontmatter and body. The digest reports `mixed-line-endings` as a warning (#68).

## 1.1.0 — 2026-12-04

- The MCP guide explains how to copy workspace TOML into a compatible host and switch workspaces (#58).
- The area map accepts `categories.prod`. Use it for production files that the default rules classify as tooling (#59).
- Use `lite_milestone_status` to park active work in `waiting` with a reason. Resume the milestone when the wait ends (#60).
- Use `lite_task_move` to transfer an unfinished task. The log records the source task and its destination (#61).
- Use `lite_milestone_note_append` to add notes and mockup references (#62).
- Writing warnings distinguish completion statements and keep version numbers in excerpts (#63, #64).

## 1.0.1 — 2026-11-21

- `mcp/README.md`: the new tool `lite_milestone_update` changes the title, the outcome and the task titles of a milestone. `lite_log` takes `corrects` to correct the text of an earlier log line, and each log line has its number `seq`. A new **Corrections of the log** section (#53).
- `WRITING.md`: the **Checks** section names the tool that corrects each text after `writing_warnings`. Do not edit the files in `.lmbrain-lite/` to correct the text (#53).
- `mcp/README.md`: the **The code analysis** section explains the limits of acyclicity and the dead code report (#54).
- `AGENT.md` and `mcp/README.md` explain the index sync before a milestone snapshot. They tell the lead what to do when the result has `quality_stale` (#55).
- The kit shows how to drop or reopen a task with `lite_task_set`. The milestone template and task format include the marker `[-]` (#56).

## 1.0.0 — 2026-11-09

- `AGENT.md`: the **Sub-agents** section is replaced by a short **Delegation** section. The lead gives the simpler tasks of an approved milestone to a less powerful model of its own host, with the sub-agent mechanism of the host: Sonnet when the lead uses Opus on Claude Code, Terra when the lead uses Sol on Codex. The lead examines the result before it sets the task. The lead does not request sub-agents through the operator (#29).
- `AGENT.md`: the **Worktrees** section describes only the worktrees that the operator makes on the Repository page (#29, #30).
- `OPERATOR.md`: the app does not start agents. The operator starts the lead in a terminal with `claude`. The dispatch section, the Sessions page, the Browser page, Ollama and Diorama are removed. The operator keeps one control: the approval of milestones (#29, #30).
- `mcp/README.md`: `lite_subagent_request` and `lite_subagent_list` are removed, with the `LMBRAIN_SUBAGENT` paragraph. Diorama is removed (#29, #30).
- `templates/subagent-brief.md` and `templates/carve-out-prompt.md` are deleted (#29).
- `UPGRADING.md`: a new **Upgrade to 1.0.0** section. The migration deletes `subagents/` and the two templates, and it logs the deletion. It stops and names a request that is still `dispatched`. A `HARNESSES.json` that declares `diorama` or the `app-hosted` browser mode gets a named error (#29, #30).
- `WRITING.md`: the list of brain text has no sub-agent requests and briefs.
- `OPERATOR.md` and `mcp/README.md`: the supported hosts are Claude Code and Codex. The app writes `.codex/config.toml` for Codex and adds the trust entry for the workspace. Antigravity is removed. A worktree gets the two registration files (#31).
- `UPGRADING.md`: `codex` is valid again in `HARNESSES.json`. The Antigravity entry of an earlier version stays until the operator removes it (#31).
- `.gitignore`: the new `runtime/` folder is ignored. The sidecar keeps one presence file there for each connection (#32).
- `mcp/README.md`: a new **The presence file** section. `OPERATOR.md`: the **MCP** chip of the top bar (#32).
- `codebase/areas.json`: a new file that the project owns, with an empty area map. The migration adds it when it is missing and never replaces it (#35).
- `AGENT.md`: a new **Code analysis** section. The lead keeps the area map, writes the notes at each milestone close, and records the custom metrics (#35).
- `mcp/README.md`: the tools `lite_code_snapshot`, `lite_code_metric_set` and `lite_code_note_set`, and a new **The code analysis** section. `OPERATOR.md` and `README.md`: the Code analysis page and the `codebase/` directory (#35).
- `UPGRADING.md`: how a project with its own statistics script moves to the code analysis of the kit (#35).
- `AGENT.md`: a new rule 7 in **Always**, and a longer **Feedback about LMBrain Lite** section. The section tells when to record a note, how to write it, and to check before the report that each problem of LMBrain Lite has a note (#45).
- `templates/resume-milestone-prompt.md`, `dreaming-session-prompt.md`, `lead-bootstrap-prompt.md` and `takeover-prompt.md`: the agent records each problem of LMBrain Lite at once (#45).
- `mcp/README.md`: the server instructions, the `kit_feedback_rule` of the digest, and the reminder at the end of a tool error (#45).
- `design/README.md`: the operator or the lead adds the mockups. The manifest gets two optional keys: `group` for the variants of one decision, and `themes`. New sections tell how the Design page forces a light or dark theme, and give the rules for a mockup. `AGENT.md` and `README.md`: the `design/` line of the folder map (#46).
- `OPERATOR.md`: a paragraph about the live map of the MCP page. `mcp/README.md`: the presence files feed the live map (#47).
- `OPERATOR.md`: the Environment page shows a tile for each tool of the toolchain. The Code Index is turned off on the **tokensave** tile (#49).
- `skills/README.md`: write the id of a skill in the log line when you use it. The Skills page shows the log lines that name each skill (#50).
- `OPERATOR.md`: **Settings → About** shows the kit history and marks the releases that the project kit does not have (#51).
- `UPGRADING.md`: the preview knows the files of each released kit, and the line endings do not count. A manual or agent upgrade that leaves an old `.kit-baseline.json` no longer shows false local changes.

## 0.2.3 — 2026-11-09

- `WRITING.md`: new kit-owned file with the writing rules. The agents talk to the operator in Italian or English. All other text is in ASD-STE100 Simplified Technical English.
- `AGENT.md`: rule 0 makes the writing rules mandatory. A new **Code navigation** section tells the lead to use the `tokensave` tools, and not to change the index.
- `OPERATOR.md`: new **Code Index** and **Writing rules** sections.
- `mcp/README.md`: the `tokensave` server entry, its ownership rule, and `writing_warnings`.
- `templates/subagent-brief.md` and `templates/lead-bootstrap-prompt.md`: the writing rules, and the worktree note for the code index.
- All kit-owned documents are rewritten in STE. The content of the rules does not change.

## 0.2.2 — 2026-09-18

- `memory/README.md`: the new Project Memory area. Its README is kit-owned; all memory records are project-owned and survive migration.
- `AGENT.md`, `OPERATOR.md`, and `mcp/README.md`: evidence-backed project memory, lead-only mutation, sub-agent reporting, and the read-only Project Memory page.

## 0.2.1 — 2026-09-06

- `OPERATOR.md`: an **Agent hosts** section. The app launches Claude Code and Diorama, installs neither, and updates only the one that owns a self-updater; Diorama's path is a machine setting because it usually lives in a virtual environment, and `diorama doctor` refuses a start before a tab opens (#20).
- `OPERATOR.md`: the dispatch card names the host and the model a dispatch will actually use before it is confirmed, and a Diorama sub-agent always runs in a dedicated worktree, because the rule that stops it asking for its own sub-agents lives in that worktree's `.mcp.json` (#20, #17).
- `AGENT.md`: the tier may be informational — the operator can send a request to a host whose model is its own configuration — and `lite_subagent_list` reports the `host` beside the `model`, where `engine` means a local engine the app does not name. A worktree is not optional for a sub-agent on such a host, and the lead still never names a model or a host (#20).
- `mcp/README.md`: both hosts read the one workspace `.mcp.json`, so it is written once; a worktree gets its own with `--root` still on the main tree, and for a sub-agent that entry declares `LMBRAIN_SUBAGENT` (#20).

## 0.2.0 — 2026-09-05

- `UPGRADING.md`: describes the assisted Pulse migration, confirmation and backup, and the agent/manual fallback for locally edited or unverified files.
- `AGENT.md`: the sub-agent section is rewritten around the request flow. The lead asks with `lite_subagent_request`, the operator dispatches or declines in Sessions, the lead reads the outcome back with `lite_subagent_list`. Sub-agents still own no project state and cannot request sub-agents (#17).
- `templates/subagent-brief.md`: what a request must contain; `templates/carve-out-prompt.md` now routes the carved-out slice through a request instead of a chat prompt (#17).
- `AGENT.md`: a project taken over from LMBrain standard keeps `.lmbrain/` as legacy, read-only material; project state lives in `.lmbrain-lite/` and changes only through the `lite_*` tools. `templates/takeover-prompt.md` drives the conversion of the standard roadmap, specs and status through the tools, without inventing work (#23).
- `AGENT.md`: a Worktrees section. Sessions may run in a linked git worktree; project state stays in the main tree through the `lite_*` tools, and the `.lmbrain-lite/` copy inside a worktree is a stale copy never to be read or edited directly. `templates/subagent-brief.md` states the same rule for the sub-agent (#18).
- `AGENT.md`: rework goes back to the sub-agent that did the work, with `rework_of` and only the feedback in the brief; the three routes and what `context_reused: false` means for the lead. A sub-agent that logged its `report` stays open, awaiting review (#22).
- `mcp/README.md`: the two sub-agent tools (#17).
- `OPERATOR.md`, `mcp/README.md`: Claude Code is the only host the app launches. The Codex and Pi hosts and their registration files are gone (#19).

## 0.1.2 — 2026-09-05

- `templates/dreaming-session-prompt.md`: operator invitation to a bounded dreaming session, with the limits `dream_capture` assumes.
- `templates/carve-out-prompt.md`: ask the lead to carve an isolated feature out of the work in progress for a second agent, and to own the review of what comes back.
- `templates/resume-milestone-prompt.md`: the Sessions starter text now lives in the kit instead of the app.
- `AGENT.md`: the agent note supports Markdown; Pulse renders it.
- The app can now migrate a project's kit for you: Pulse offers a migration prompt and, when nothing would be lost, a one-click upgrade. `UPGRADING.md` remains the authority on which files the kit owns.

## 0.1.1 — 2026-09-04

First published kit.

- `AGENT.md`: operating contract for the lead agent (plan, work, log, block, sub-agents).
- `OPERATOR.md`: human guide. One control: approve milestones.
- `milestones/M-NN.md`: source of truth for the roadmap; tasks as a checklist (`[ ]`, `[x]`, `[!]`).
- `ROADMAP.md`: generated index, never edited by hand.
- `LOG.md`, `NOTE.md`: append-only action log and the one-line Pulse note.
- `templates/`: milestone, skill, and lead bootstrap prompt.
- `mcp/README.md`: registration and the `lite_*` tool list.
