# Changelog

The desktop app, the `lmbrain-lite-mcp` sidecar, and the bundled kit share one version. Kit-only changes are also listed in `kit/.lmbrain-lite/CHANGELOG.md`.

## 1.4.1 — 2026-12-22

- The app, the sidecar, and the kit use version 1.4.1.
- **Kit migration.** The migration, its preview and its prompt now include `.lmbrain-lite/.gitattributes`. The migration to 1.4.0 kept the old file, thus the merge rules for `LOG.md` and `ROADMAP.md` did not apply (#108).
- **Log corrections.** Each log entry has its stable `key`, and `corrects` of `lite_log` takes the key. A line number writes nothing, because a merge can give the number to a different line. The error then shows the key and the text of that line (#109).
- **Dead functions in C++.** The code analysis joins the declaration of a member function to its definition. A private function that has a call is no longer in the list, and a dead one shows the place of its definition (#110).
- **Area matrix in C++.** A call between two C or C++ files counts only when the source file includes a file that declares its target, directly or through other files. Calls to engine functions no longer show as calls to a project function with the same name. The file graph uses the same rule, thus the health score of a C++ project can change (#111).
- **Data files.** The code analysis counts JSON, YAML, TOML, INI, XML and other data files as data, not as production or test code. The page shows their lines apart from the code. It does not compare the lines of two snapshots when only one of them has the new rule (#112).
- **Verdict in a gamedev project.** The Roadmap shows **Accept** and **Request changes** for a milestone in review that has no visual review. A milestone with a visual review has **Open Visual review**, which opens that milestone. Pulse gives the correct link for each milestone that waits for you (#113).
- **Audio and feel reviews.** `lite_look_review` accepts an audio task with a sound file or a video, without a picture and without a reference. The Visual review page plays sounds and videos, and takes notes about them. The gamedev checklist has classes for look, feel and audio (#114).
- **Review records.** One review file that cannot be read no longer hides the other reviews. A diagnostic names the file.
- **Low windows.** The page list of the sidebar scrolls when the window is too low for it. Before, a gamedev project cut the bottom of each page.

## 1.4.0 — 2026-12-21

- The app, the sidecar, and the kit use version 1.4.0.
- **LAN peering.** Two or more computers with the same project open find each other with mDNS and pair one time: the operator of the other computer accepts the request, compares a verification code, and the first computer types a PIN. Five wrong PINs lock new pairings for five minutes. Each app reads a signed snapshot of each peer every 10 seconds: the active tasks, the claims, the plan, the notices, the note, the dirty paths and the health of `main`. Different projects exchange nothing, and peering is off by default (#97, #98).
- **Peers for the agents.** `lite_digest` has a `peering` section. `lite_claim` and `lite_release` tell the peers which task you work on or will do next, with the paths of files that git cannot merge. `lite_notice` sends `heads-up`, `main-broken` and `main-fixed`. Each tool result carries the new `peer_alerts` of the session. `AGENT.md` has the *Peers* directive (#99, #100, #101).
- **Peers in the app.** Settings has a Peering tab: the view of origin, LAN peering, the computers in the LAN and the pairing. Pulse has a Peers card with the peers, the alerts and your claims (#102).
- **View of origin.** The app fetches origin every 120 seconds and reads the milestone files on the upstream branch. A blocked task can wait for other tasks (`waits_for`), and `dependency-ready` tells when such a task is done and pushed. `behind-origin` tells when missing commits change your work (#95, #96).
- **One branch, two computers.** The log records the machine of the actor (`lead@studio`), and Insights splits the activity by machine (#91). New ids go above the ids of origin and the peers; `lite_task_renumber` repairs a duplicate (#92). `LOG.md` merges without conflicts, and the local `ROADMAP.md` stays at a merge; `lite_roadmap_regenerate` writes it again (#93). A log correction keeps its line after a merge (#94).
- **Assets without a mesh.** `lite_perf_budget_set` with `mesh: false` declares an asset class with no triangle budget, and `lite_asset_set` accepts it (#103).
- **Reference machine.** `lite_perf_reference_set` sets the reference machine with a reason and a history entry (#104).
- **Writing checks.** A participle before a noun, as in "Its types are closed forest", no longer raises a passive-voice warning (#105).
- **Look reviews.** `lite_look_review` accepts paths from `.lmbrain-lite/` and from the project root, and records the second form (#106).

## 1.3.1 — 2026-12-19

- The app, the sidecar, and the kit use version 1.3.1.
- **Kit migration prompt.** The prompt lists the files of the migration preview, with `profiles/` and `.gitignore`. `lite_profile_set` stops before the first write when a gamedev template is missing (#87).
- **Gamedev prompts.** The conversion and bootstrap prompts name only files that the kit has at that step. The conversion accepts each kit from 1.2.0 (#88).
- **Reduce GPU use.** A switch in Settings, Appearance, removes the dot grid, the blur and every animation immediately. On Windows, the app also draws without the GPU after a restart. The switch is off by default and keeps the value of Background motion (#89).
- **Dot grid.** With motion off, the dot grid stays visible after a change of the window size (#89).

## 1.3.0 — 2026-12-18

- The app, the sidecar, and the kit use version 1.3.0.
- **Look board.** Gamedev operators see the art direction with its palette, the reference pictures, the history of the approved looks of each shot and the defect classes. A reference can be marked obsolete, and a look review refuses an obsolete reference (#79).
- **Scenes.** The Scenes page lists the test scenes of `scenes.md` with their shots and last captures. The Launch button runs only the command of that row and asks before a second instance. The lead marks the scene that shows the state of the art with `lite_scene_mark` (#82).
- **Performance.** `lite_perf_record` records measurements for the active milestone only. `lite_perf_budget_set` keeps the history of each budget change with a reason. The Performance page shows the budgets, the trends and the values over budget (#81).
- **Assets.** `lite_asset_set` keeps the asset manifest. The Assets page shows a board by status with prompts, triangle budgets, licences and costs. Only the operator approves or rejects an asset (#80).
- **Unreal Engine.** The gamedev profile accepts `engine: unreal`, with Unreal skills and git templates. The code analysis keeps reflected `UFUNCTION` functions and `override` methods out of the dead-code list and tells that Blueprint assets are not analysed (#83).
- **Kit skills.** A gamedev skill that the kit ships has `source: kit`. A kit migration updates an unchanged copy and reports a changed copy as a local change. Unchanged copies of 1.2.0 projects become kit-owned (#85).

## 1.2.0 — 2026-12-18

- The app, the sidecar, and the kit use version 1.2.0.
- **Visual review page.** Gamedev operators compare captures and references, inspect native resolution and add pin annotations. Approval preserves captures; change requests create linked tasks. Pulse shows reviews and open defects (#78).
- **Gamedev conversion.** Pulse copies a conversion prompt for standard projects on kit 1.2.0. The lead converts existing game design, art, captures, scenes, performance values and rules with operator controls (#77).
- **Gamedev bootstrap.** `lite_profile_set` enables Unity, Godot or custom gamedev kits without replacing project files. The bootstrap interview leads to an M-01 game harness. Picker and Settings show the profile (#76).
- **Engine profiles.** Gamedev kits materialize capture, harness, hygiene, asset, performance and spatial skills only for the selected Unity, Godot or custom engine (#75).
- **Operator review.** Completed milestones can wait in `review`. The operator accepts them or returns them with notes that become tasks. Gamedev sensory work requires review, and accepted captures move to `look/approved/M-NN/` (#74).
- **Parallel sessions.** Different sessions can activate different milestones. The digest, Pulse and Roadmap show all active work. Metric updates require an explicit active milestone when the selection is ambiguous (#69).
- **Visual review.** Tasks can have kind `look`, `feel` or `audio`. `lite_look_review` records fresh evidence, an independent critic verdict, triage and unverified items. Only the lead can close a sensory task with a valid review (#73).
- **Kit profiles.** `PROFILE.json` selects the standard or gamedev profile and its engine. The digest exposes the selection and gamedev pointers. Migration adds the gamedev structure only to gamedev projects and preserves project-owned material (#72).
- **Roadmap tool.** `lite_roadmap` filters by one or more statuses and has a compact `brief` form with task counts. The full form stays the default (#70).
- **Code metrics.** A custom metric changes only a generic current snapshot or the snapshot of an active milestone. Closed milestone snapshots stay unchanged, and the next snapshot receives the metric (#71).
- **Milestones.** Mixed LF and CRLF line endings no longer make a milestone malformed. The digest reports `mixed-line-endings` as a warning, and governed writes keep the body line endings (#68).

## 1.1.0 — 2026-12-04

- **MCP setup for other hosts.** Copy the current workspace's TOML from the MCP page. The kit guide explains manual setup and how to switch workspaces (#58).
- **Code analysis.** Use `categories.prod` to count game scripts as production. The dead-code list excludes the Unity entry points covered by the new checks (#59, #65).
- **Milestones.** Park work with a waiting reason and resume it later. Move unfinished tasks between milestones and append milestone notes through MCP (#60, #61, #62).
- **Writing checks.** Completion statements such as `M-01 is done` no longer raise a passive-voice warning. Warning excerpts keep version numbers (#63, #64).
- **Known limitation.** The tokensave index can miss references to delegate targets and misresolve Rust calls to same-named methods. Code analysis can still report those functions as dead (#65, #66).

## 1.0.0 — unreleased

### Removed
- **The app-side sub-agent dispatch (#29).** The request cards, the Dispatch and Decline controls, the concurrency setting, the tools `lite_subagent_request` and `lite_subagent_list`, the `LMBRAIN_SUBAGENT` rule and the `subagents/` folder of the kit are removed. The lead delegates with the sub-agent mechanism of its own host. The log still records `by: sub:<name>`, and Insights still shows the split by actor.
- **The agent sessions in the app (#30).** The Sessions page, the embedded terminal, the history search, the Ollama route, the Diorama host, and the Browser page with the `app-hosted` browser mode are removed. The app starts no agent: the operator runs `claude` in a terminal, and the app registers the sidecar in `.mcp.json`. **Settings → Harnesses** still examines Claude Code and can run `claude update`.
- **The Graph page (#33).** The force-directed map of the wikilinks and its menu entry are removed. Wiki keeps its links and backlinks.
- **The Antigravity registration (#31).** The app does not write the `lmbrain-lite` entry in the user-global Antigravity configuration. An entry from an earlier version stays until you remove it: see `UPGRADING.md` of the kit.

### App
- **Two agent hosts: Claude Code and Codex (#31).** On each open, the app writes `.mcp.json` for Claude Code and `.codex/config.toml` (`mcp_servers.lmbrain-lite`) for Codex, with the same command. It adds the trust entry for the workspace to `$CODEX_HOME/config.toml` when the entry is missing and the Codex home exists. A second open changes nothing, and unrelated keys stay. **Settings → Harnesses** examines the two hosts and can run `claude update` or `codex update` when you confirm. In `HARNESSES.json`, the host `codex` is valid again.
- **MCP monitor in the top bar (#32).** The **MCP** chip replaces the sessions chip. It shows `MCP · N connected` when agent hosts are connected, `MCP idle` when the server is registered and no host is connected, and `MCP degraded` or `MCP missing` when the registration has a problem. The tooltip lists each connection (the host, the start time, the last tool) and each problem. A click opens the MCP page, which has a new **Live connections** card and shows the state of each registration file. The refresh button of the top bar also examines the registration again.
- **The MCP page shows the tools of the sidecar registry (#34).** The command `mcp_tool_catalog` returns the name, the category and the description of each tool from `lmbrain-mcp/src/registry.rs`, in registry order. The page groups the tools by category and shows the same text that the agent sees in `tools/list`. The hand-made list `src/lib/mcpCatalog.ts` is removed. The catalog of the `?mock` UI is generated from the registry, and a test fails when it is out of date.
- A new card, **Other MCP servers in this workspace**, lists the entries of `.mcp.json` and `.codex/config.toml` that are not `lmbrain-lite`: the name, the host, the command, and whether the app wrote the entry (the code index, the browser capability) or the operator did. The app does not start these servers, thus it shows no tools for them.
- The registration state compares the files on disk with what the app wrote at open: a file that was not written, an entry that changed after the open, and a command that does not resolve to an executable are reported with the reason.
- The sidecar keeps a presence file, `.lmbrain-lite/runtime/sidecar-<pid>.json`, while a host is connected, and deletes it when the connection closes. The app reads the files through the file watcher, without polling, and deletes the file of a process that does not run.
- A `HARNESSES.json` that declares `diorama`, or `browser_mcp` with `mode: app-hosted`, gets a named error that says what to delete. The app does not rewrite the file.
- The kit migration deletes `.lmbrain-lite/subagents/` and the templates `subagent-brief.md` and `carve-out-prompt.md`, and it adds a line to the log. It stops and names a request that is still `dispatched` or `awaiting_review`. The Pulse card shows the reason when a migration is blocked.
- Worktrees stay on **Repository** as an operator tool. A worktree gets its own `.mcp.json` and `.codex/config.toml`, pinned to the main tree.
- **Shared visual components and motion rules (#37).** `src/components/Viz` has the components that the 1.0.0 pages use: `AnimatedNumber`, `KpiTile`, `Sparkline`, `ProgressRing`, `SegmentBar`, `ChartFrame`, `Tooltip`, `DetailDrawer`, `ChipFilter`, `EmptyState` and `Skeleton`. The app has one tooltip element: it follows the pointer, opens on keyboard focus and closes on Escape.
- The palette for data is in `global.css` as CSS variables, with the same values in `Viz/palette.ts`: ten series colours in a fixed order, the status colours (`done`, `active`, `approved`, `proposed`, `blocked`, `dropped`) and the actor colours (`lead`, `sub:*`, `operator`). A test fails when the two lists are different.
- Motion has one source. The stylesheet animates through the duration variables `--dur-1`, `--dur-2`, `--dur-3`, `--dur` and `--dur-stagger`, and scripts use `useMotion()`. With **Settings → Background motion** off, or when the system asks for reduced motion, each duration is 0 and no animation runs. Before this change, the setting was saved but nothing read it; now it also stops the dot grid.
- The page transition uses `--dur-2`, and the class `lt-stagger` makes the children of an element enter in sequence.
- The app uses eight d3 modules (`d3-scale`, `d3-shape`, `d3-interpolate`, `d3-hierarchy`, `d3-chord`, `d3-force`, `d3-selection`, `d3-transition`), not the full `d3` package.
- The development page `?mock&viz` shows each component in each state, with a switch for motion.
- **Code analysis page (#36).** A new page, **Code analysis**, shows the code snapshots of the workspace in five chapters: **Code map** (a treemap of the files in their areas, with a zoom into one area), **Growth** (the production code by area at each milestone, with the tests below), **Risk** (the commits against the cognitive complexity of each file, with the hot zone), **Structure** (the dependencies between the areas and the health dimensions) and **Change coupling** (the files of different areas that change in the same commits).
- The **Colour by** control changes the colour of the map: area, language, complexity, churn or tests. The legend follows the control.
- A time control at the bottom of the page has one position for each milestone snapshot and one for the current snapshot. It moves the map, the growth chart, the headline figures and the details. You can drag it, use the arrow keys, Home and End, or push **Play**.
- The **Guided tour** panel shows the notes that the lead wrote with `lite_code_note_set`, one step at a time. Each step opens its chapter and its lens and highlights its area, file or pair of files. When a snapshot has no notes, the panel gives a prompt for the lead that you can copy.
- The **Details** panel shows the selected file: its lines at each milestone, how it compares with the other files, and its most complex functions. **Open in editor** opens the file with the default program of the system (the new command `open_workspace_file`, which accepts only a path in the workspace). **Capture as dream** copies a prompt for the lead: the app does not write a dream.
- A snapshot without git data or without quality data shows the reason in the chapter that needs the data. A workspace without snapshots shows how to make the first one.
- **Pulse** shows the last milestone that has a snapshot, with the lines that it added and the number of hot files. On the **Roadmap**, an open milestone that has a snapshot shows the lines that it added and the three areas that changed most. The two lines open the page at that milestone.
- The new commands `get_code_history`, `get_code_snapshot` and `get_code_note` read the files of `.lmbrain-lite/codebase/`. The file watcher reports a change in that folder, and the page reads the data again.

### Sidecar
- **Code analysis snapshots (#35).** The new tool `lite_code_snapshot` computes a snapshot of the workspace in Rust, with no script for each project: the lines by language and category (`tokei`), the test cases, the product areas of `codebase/areas.json`, the git churn and change coupling, the dependencies of each ecosystem, the milestones, and the quality data that it reads from the tokensave index. A workspace without an index gets a snapshot with no quality section and the reason. The snapshot is typed in `lmbrain-core` with `schema_version`, and the TypeScript types are exported.
- `lite_milestone_status` makes the snapshot of a milestone when the milestone goes to `done`: it writes `codebase/snapshots/<M-NN>.json` and updates `codebase/current.json`. A snapshot that fails does not undo the status change: the result has `code_snapshot_warning`.
- `lite_code_snapshot { rebuild_history: true }` recreates the snapshots of the past milestones from the `commit` lines of the kit log. It counts the tree of each commit with git and does not read the commit subjects.
- `lite_code_metric_set` records a custom metric, and `lite_code_note_set` writes the notes of the lead for a snapshot as steps with a focus.
- New diagnostics: `code-areas-invalid`, `code-areas-unmapped`, `code-quality-missing` and `code-history-stale`.
- The kit migration adds `codebase/areas.json` when it is missing. It never replaces the area map of the project.

### Kit
- `AGENT.md` has a new **Code analysis** section, and `mcp/README.md` describes the three tools, the files of `codebase/` and the keys of `areas.json`. `UPGRADING.md` tells a project with its own statistics script how to move to the kit (#35).
- `AGENT.md` has a short **Delegation** directive in place of the **Sub-agents** section: Opus delegates to Sonnet on Claude Code, Sol delegates to Terra on Codex. `OPERATOR.md` and `mcp/README.md` describe an app that starts no agent. See `kit/.lmbrain-lite/CHANGELOG.md`.

## 0.2.3 — 2026-11-09

### App
- **Code Index.** The app indexes each workspace with the tokensave that is installed on the machine, and registers the `tokensave` MCP server for the agents. It is on by default. You can turn it off for one workspace (the Code Index card on **Environment**) or for all workspaces (**Settings → General**).
- The app finds tokensave in this order: the machine-local path, `PATH`, then the usual install locations. When tokensave is missing or older than 7.16.0, the card shows the install or upgrade commands for the platform (Windows first on Windows), a path field, and **Check again**. The app never installs, upgrades or configures tokensave globally, and it never runs `tokensave install`.
- On workspace open, the app runs `tokensave init --no-git-hook` (no TTY, so no prompt and no git hooks), merges the brain scope into `.tokensave/config.json`, and runs `tokensave sync`. **Sync now** and **Rebuild index** (`sync --force`) are on the card. Pulse shows a chip with the state.
- The index includes `knowledge/`, `milestones/`, `memory/`, `skills/`, `design/` and `PROJECT.md`. It excludes the log, the roadmap, the note, sessions, sub-agent requests, templates, reports, dreams and audit files.
- Each `.mcp.json` that the app writes gets the owned `tokensave` entry: `serve --path <main tree>` with `TOKENSAVE_UPDATE_CHECK=off`. A worktree gets the same entry, pinned to the main tree. The app never changes a `tokensave` entry of a different form. Off removes only the owned entry; `.tokensave/` stays.

### Core and MCP
- **Writing contract.** The agents talk to the operator in Italian or English. All brain text, code, comments, documentation, commits and pull requests are in ASD-STE100 Simplified Technical English. `lite_digest` carries the contract as `writing_rules`, each free-text parameter of a writing tool says it, and the seeded sub-agent brief and the `AGENTS.md` block repeat it.
- `lmbrain-core::writing` checks the mechanical STE rules: sentence length, paragraph length, a passive-voice hint, and text that is not English. Writing tools return `writing_warnings` after the write. The check never stops a write.
- `lmbrain-core::code_index`: the brain scope, the owned `.mcp.json` entry and its ownership rule, and the index facts. New diagnostic `code-index-missing`.

### Kit
- New kit-owned `WRITING.md`. `AGENT.md` gets rule 0 (the writing rules) and a **Code navigation** section. All kit-owned documents and the bootstrap and sub-agent templates are rewritten in STE. See `kit/.lmbrain-lite/CHANGELOG.md`.

## 0.2.2 — 2026-09-18

### App
- A read-only **Project Memory** page records concise, evidence-backed facts about other locally cloned Git repositories. It supports search, relationship/status/tag/local-availability filters, provenance detail, Markdown records, watcher refresh, Wiki/search participation, and unread state without offering mutation controls.

### Core and MCP
- `memory/projects/MEM-NNN-*.md` stores repository identity, a bounded Git-state encounter history, evidence paths, timestamps, relevance, tags, and archive state. External checkouts are resolved read-only, evidence is kept inside their Git root, current-workspace paths are rejected, remote credentials are refused, and matching remotes deduplicate clones.
- `lite_memory_list`, `lite_memory_get`, `lite_memory_remember`, and `lite_memory_archive` expose the feature. Only the lead can mutate memory; sub-agent sessions are refused before writes.

### Kit
- The kit adds `memory/README.md`; project records remain protected during migration. The lead and operator contracts explain the evidence, no-scanning, read-only, and portable-path rules.

## 0.2.1 — 2026-09-06

### App
- Diorama is a host LMBrain Lite knows about. `diorama` is a host key in `.lmbrain-lite/HARNESSES.json` and an agent host in the app, and the Harnesses tab probes and reports it with its version. It reads the workspace `.mcp.json` in the same shape Claude Code does, so it takes the same sidecar entry and no capability of its own: `browser_mcp` or `lsp` under `diorama` is rejected with the reason rather than ignored, and the one `.mcp.json` both hosts read is planned and written exactly once — by `claude-code` when it is enabled, since it alone owns the browser entry beside the sidecar, by `diorama` when it is the only host enabled, which then leaves a browser entry it did not write exactly where it found it. LMBrain Lite never updates Diorama, whose wheel belongs to `pip`: the Harnesses row says so and shows the command instead of an update button that cannot work. (#20).
- Diorama sessions start from **New session**. The host is chosen beside Claude Code and is native-only — the engine and the model are Diorama's own configuration, so the route and model choices leave the dialog rather than staying there meaning nothing. The session runs `diorama tui --workspace <cwd>` under an id the app assigns, or reopens one with `--resume-id`, and the workspace is passed explicitly so a session in a worktree is that tree while the sidecar's `--root` stays on the main tree. Before the tab exists the app runs `diorama doctor` and refuses the start with what doctor said: its failing lines and verdict on a non-zero exit, and — on a zero exit — an `.mcp.json` doctor warned it could not use, because a session that cannot reach the sidecar would open healthy-looking with none of the `lite_*` tools (#20).
- Diorama is a dispatch target. The card offers it beside Claude Code and says which host and which model a dispatch will actually use before it is confirmed: the tier resolves to a Claude model on Claude Code and stays informational on Diorama, whose engine is the operator's own configuration. Because Diorama gives an MCP server only the environment its `.mcp.json` entry declares, the one-level dispatch rule cannot ride in the session environment as it does for Claude Code: a Diorama sub-agent runs in a worktree and that worktree's entry declares `LMBRAIN_SUBAGENT`, while the main tree's file — the lead's too — never carries it. A Diorama dispatch without a worktree is refused with that reason instead of opening unenforced, a later session in the worktree clears the flag, and a queued request reopens on the host and model that were confirmed (#20, #17).
- `.diorama/` joins `.mcp.json`, `.claude/` and `AGENTS.md` as local generated state: Diorama keeps its resumable sessions under `<workspace>/.diorama/sessions`, so a workspace that has run one has that directory and it is gitignored rather than left as untracked noise (#20).
- The machine's Diorama path. Diorama lives in a virtual environment and is frequently not on `PATH`, so the Harnesses card carries one setting for it, set once for the machine rather than passed per session: the configured path wins, `PATH` is the fallback, and a saved path must be absolute and exist when it is saved. A path that stops resolving later is reported as missing **with the path that was tried**, and the card says which route resolved the executable, so a stale copy on `PATH` shadowing the virtual environment is visible instead of puzzling. The preference sits beside the others in the app data directory and never reaches the kit (#20).

### Kit (0.2.1)
- `OPERATOR.md` gains an **Agent hosts** section and describes the dispatch card naming host and model, and the worktree a Diorama sub-agent always runs in; `AGENT.md` states that the tier may be informational and that `lite_subagent_list` reports the host beside the model; `mcp/README.md` describes the one `.mcp.json` both hosts read and the sub-agent entry in a worktree (#20).

### Fixed
- The Sessions sidebar scrolls as one column. The session list, the starters and the sub-agent requests no longer each scroll inside it, and the requests block no longer takes 46vh of the column: with a dispatch request open the session list keeps its rows and the whole sidebar scrolls instead. A long model name or starter hint wraps rather than widening the sidebar, and the session card's layout moved out of an inline style into the stylesheet (#25).

## 0.2.0 — 2026-09-05

### App
- Operator-gated sub-agent dispatch. The lead asks with the new `lite_subagent_request` tool (task, brief, files, exit criterion, and a tier: implementation, mechanical, or research); the request is a Markdown file under `.lmbrain-lite/subagents/` that appears in Sessions as a card with **Dispatch** and **Decline**. Dispatch opens a session labelled `sub:<name>` on the model the tier resolves to (Sonnet, or Haiku for the cheap tiers, never Opus) with the brief already pasted in; Decline writes the reason back for the lead, who reads outcomes with `lite_subagent_list`. A concurrency cap (default 2, Settings → General) queues a confirmed dispatch until a slot frees. A dispatched session cannot dispatch in turn (#17).
- `--model` for every native Claude session: **New session** offers Default, Opus, Sonnet or Haiku from a closed set (#17).
- Take over an LMBrain standard project. Opening a repository with `.lmbrain/` and no `.lmbrain-lite/` no longer offers a bare initialize beside a full standard project: the picker shows an inventory (milestones, specs per state, what is carried, and every family Lite has no destination for) and offers **Take over as a Lite project**. The mechanical pass initializes the kit with a recorded baseline, carries `knowledge/`, `skills/`, `design/` and `reports/`, registers the sidecar and repoints the `AGENTS.md` block at the Lite contract; `.lmbrain/` is never written and the take-over is refused once `.lmbrain-lite/` exists. Pulse then offers a Lite-specific take-over prompt that drives the agent through the `lite_*` tools without inventing work (#23).
- An **Insights** page, after Roadmap, built on the log rather than on the standard app's review lifecycle: activity over time by actor, milestone lead time from `created` to the logged done transition (the `updated` date stands in at lower confidence; no usable date is excluded and counted), what is stuck (blocked tasks and active milestones by idle time), the actor split, and cadence facts. Delegation and worktree sections appear only once they have data. A reliability footer declares what every number rests on; every ratio states its denominator, unknowns are never zeros, and a fresh project gets honest empty states instead of a flat line. Computed in Rust by `get_insights` with unit-tested derivations; charts are hand-rolled on the existing primitives with no new dependency (#21).
- A **Browser** page mirroring the agent's Playwright Chromium. A new `app-hosted` mode for the `browser_mcp` capability makes the app launch and supervise the Playwright-provisioned Chromium on a loopback CDP port in a throwaway profile, and hand the endpoint to the session as `LMBRAIN_BROWSER_CDP`; the derived `.mcp.json` entry carries `--cdp-endpoint ${LMBRAIN_BROWSER_CDP}` in place of `--isolated`, so the endpoint is never in a file. The page shows the live screencast, URL, title, history and state, and can stop the browser; it is read-only, and `isolated` behaves exactly as before (#16).
- Git worktrees for parallel sessions, with project state pinned to the main tree. Repository gains **Create**, **Remove** and **Prune** for linked worktrees, placed beside the repository and resolved only through git's registry; Remove refuses a dirty tree or a live session and says which. A session can start in a worktree from **New session**, its tab says so, and its `.mcp.json` points the sidecar's `--root` at the main tree so every `lite_*` call lands in the one project state. The dispatch card offers a dedicated worktree on `agent/<task-id>-<slug>`, recorded in the request; a rework lands in the same worktree (#18).
- Rework goes back to the sub-agent that did the work. Every native session is launched under a host session id the app assigns (`claude --session-id`), the request records it, and a `rework_of` request is routed cheapest first: into the running session, by resuming the host session (`claude --resume`), or into a fresh session that is told the original brief, the feedback and the prior log, with the card, the request file and `lite_subagent_list` stating that context was not reused. A sub-agent that logs its report stays open, marked awaiting review (#22).

### Removed
- The Codex and Pi agent hosts. Lite launches Claude Code only, natively or through Ollama. With them go the `.codex/config.toml` and `.pi/mcp.json` registration, the Codex trust entry, the Pi MCP-extension preflight that ran `pi list --approve` before every Pi session, and the per-session Codex executable override. A `HARNESSES.json` that still declares `codex` or `pi` fails validation with an error that names the host, the `hosts.<key>` section to delete and the version that dropped it, instead of a generic unknown-field failure (#19).

### Kit (0.2.0)
- `AGENT.md` rewrites the sub-agent section around the request flow; `templates/subagent-brief.md` is new and `templates/carve-out-prompt.md` routes through a request; `OPERATOR.md` gains the dispatch step (#17).
- `OPERATOR.md` and `mcp/README.md` describe the hosts that exist (#19).

## 0.1.2 — 2026-09-05

Maintenance release. Fixes sourced from 0.1.1 kit feedback (KIT-NOTE-001..003), plus operator-requested changes.

### Fixed
- Milestone titles containing `:` — or any other YAML metacharacter — no longer produce an unparseable milestone file. Free-text frontmatter values are now emitted through one quoting helper (#1).
- `lite_milestone_create` and every other milestone mutation now fail with the parse error and the file path instead of returning a milestone with `malformed: true`; a malformed milestone is rendered as malformed in `ROADMAP.md` rather than as an empty one (#2).
- The Sessions starters no longer point at kit templates a workspace on an older kit does not have; the full prompt is copied instead (#14).
- `lite_note_set` no longer clears `NOTE.md` when `text` is missing or is not a string. Clearing requires an explicit empty string, and the payload says whether the note was written or cleared (#3).

### App
- One design language across every page: the views inherited from the standard app now use the Lite icon set, components and tokens. The Material Symbols web font is gone, so the app draws its icons without the network (#4).
- The page title is owned by the top bar alone; body headers carry actions only, so no page shows its title twice (#4).
- Pulse clamps the agent note to the card and opens the full note in a modal, so a long hand-off note no longer stretches the page (#5).
- The agent note renders as Markdown, with navigable wikilinks (#6).
- In-app updates against the private release repository, using the operator's own GitHub PAT so the app carries no shared secret. An **Updates** panel in Settings, and a control in the title bar that appears only when there is an update (#9, #10, #11).
- Sessions: two more ready-made prompts in **Start with** — invite a bounded dreaming session, and carve out an isolated feature to hand to a second agent (#7).

### Kit migration
- Kit upgrades are no longer a manual file-copying exercise. `lmbrain-core` gained a migration mechanism with a recorded baseline, a classified preview and a staged, backed-up apply, following the file rules the kit's own `UPGRADING.md` states (#12).
- Pulse shows a card when the project kit is behind the bundled one, comparing the versions, saying what would be realigned and what carries local edits, and offering a Lite-specific migration prompt for the agent — plus a one-click migration when nothing would be lost (#13).

### Release
- Installers are signed and the release carries `latest.json`, so the app can verify what it installs (#9).

### Kit (0.1.2)
- `templates/dreaming-session-prompt.md` and `templates/carve-out-prompt.md`; the resume prompt moves into `templates/resume-milestone-prompt.md` so every starter's text lives in the kit.
- `AGENT.md` states that the agent note supports Markdown.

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
