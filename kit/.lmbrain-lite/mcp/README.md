# MCP registration

When the LMBrain Lite app opens a workspace, it registers two MCP servers **automatically**.

## The `lmbrain-lite` server

The `lmbrain-lite-mcp` server operates on this repository only.

- **Claude Code**: the app writes a `lmbrain-lite` entry in the `.mcp.json` at the root of the workspace. The entry points to the binary with `--root <workspace>`. Claude Code reads this file when you start it in the workspace.
- **Codex**: the app writes a `mcp_servers.lmbrain-lite` table in the `.codex/config.toml` at the root of the workspace, with the same command and `--root <workspace>`. Codex reads this file only in a directory that it trusts. Thus the app adds a trust entry for the workspace to the user configuration of Codex, `~/.codex/config.toml`, when the entry is missing.

The app writes the two files each time the workspace opens. It changes only its own entry. If the entry is already correct, the app does not write the file.

A git worktree that the app makes gets its own `.mcp.json` and its own `.codex/config.toml`. The `--root` in the two files points to the main tree.

The app finds the command in this order: `LMBRAIN_MCP_BIN`, a binary in the directory of the app, then `PATH`.

### The presence file

Each host starts its own `lmbrain-lite-mcp` process. While a process runs, it keeps the file `.lmbrain-lite/runtime/sidecar-<pid>.json`. The file contains the process id, the start time, the name and the version of the client, and the last tool call. The process deletes the file when the host closes the connection.

The app reads these files to show the **MCP** chip in the top bar and the live map on the MCP page. The app deletes the file of a process that does not run. The `runtime/` folder is local: git ignores it. Do not edit these files.

## The `tokensave` server (Code Index)

When the Code Index is ready, the app adds a `tokensave` entry to `.mcp.json`:

```json
"tokensave": {
  "command": "<absolute path of tokensave>",
  "args": ["serve", "--path", "<absolute path of the main tree>"],
  "env": { "TOKENSAVE_UPDATE_CHECK": "off" }
}
```

- `--path` always points to the main tree, also in a worktree.
- The app writes and removes only an entry with this exact form. It does not change a `tokensave` entry that a different tool or the operator wrote.
- When the operator turns the Code Index off, the app removes its entry.

## Manual setup for other hosts

On the app's **MCP** page, copy the TOML under **Manual setup**. If the host accepts `mcp_servers` tables, merge them into the host configuration. Replace existing tables with the same names. Keep unrelated settings. The snippet includes tokensave when the Code Index is enabled and its binary is available.

Save the file and restart the host. Check the tool list for `lite_digest` and for tokensave tools when the snippet includes them. Call `lite_digest` to confirm the intended workspace.

A Windows Kimi Work desktop report found that placing these tables in its user-level runtime configuration and restarting the client restored the tools. This desktop procedure has not yet been verified on a current installation; the configuration location and supported format may vary. The [Kimi Code CLI](https://moonshotai.github.io/kimi-code/en/configuration/config-files) has a separate JSON setup.

A user-level configuration retains the copied workspace paths. When switching workspaces, open the new workspace in LMBrain Lite, copy its tables again, replace the previous entries, and restart the host. Check the tools and workspace again.

## Kit profiles

`PROFILE.json` selects `standard` or `gamedev` and the engine `unity`, `godot`, `unreal` or `custom`. A kit without the file is standard. The digest gives the profile, engine, focus and pointers to the active profile files. `lite_profile_set` stops before the first write when a template in `profiles/gamedev/` is missing. A gamedev project uses `GAMEDEV.md` and the files under `look/`. The migration does not add operational gamedev files to a standard project and never replaces project-owned game material.

In a gamedev project, the digest also gives two pointers:

- `obsolete_references`: the reference pictures that the operator marked obsolete on the Look board. Do not use them as a target.
- `state_of_the_art`: the scene that shows the current state of the game, as the lead set it with `lite_scene_mark`.

## Tools of the `lmbrain-lite` server

| Tool | Function |
| --- | --- |
| `lite_digest` | Read this first. It gives the milestones, the active milestone and the task lists. It also gives the last log lines, the note, the diagnostics and the writing rules. The `peering` section gives the view of origin, the open alerts, your claims and the peers. |
| `lite_roadmap` | All milestones with all their tasks by default. Use `brief: true` for id, title, status, order, and open and total task counts without task lists. `status` accepts one status or a list. |
| `lite_log_read` | The newest log lines, each with its stable `key`. |
| `lite_memory_list` / `_get` | Read the summaries of Project Memory, or one full record. |
| `lite_memory_remember` | Make or update a record, with evidence, about an examined external Git repository. Only for the lead. |
| `lite_memory_archive` | Archive a record and keep its history. Only for the lead. |
| `lite_milestone_create` | Make a new `proposed` milestone with tasks. |
| `lite_milestone_update` | Change the title, the outcome or the task titles of a milestone. The title changes only in `proposed`. The outcome and the task titles change in `proposed`, `approved` and `active`. |
| `lite_milestone_note_append` | Append a note to a milestone in `proposed`, `approved` or `active`. Creates the Notes section if needed and records the change in the log. |
| `lite_milestone_status` | Change the status of a milestone. Park `active` work with `waiting` and a reason; resume with `active` when no other milestone is active. Only the operator can set `approved`. |
| `lite_milestones_reorder` | Set the priorities. |
| `lite_look_board` | Read the look board of a gamedev project: the art direction, the references, the approved looks of each shot and the checklist. A reference with `obsolete` is not valid. |
| `lite_scenes` | Read the scenes of `scenes.md` with their shots, last captures and milestones, and the state-of-the-art marker. |
| `lite_scene_mark` | Set the scene that shows the state of the art. Only for the lead. The scene must be a row of `scenes.md`. |
| `lite_task_add` | Add a task to a milestone. |
| `lite_task_move` | Move unfinished work between milestones, keeping a link and blocked reason. |
| `lite_task_set` | Set a task to `open`, `done`, `blocked` or `dropped`. Give a reason for a blocked or dropped task. A blocked task can give `waits_for`: the tasks that it waits for. |
| `lite_task_renumber` | Give a new id to one of two tasks with the same id, for example after a merge from a second computer. |
| `lite_roadmap_regenerate` | Write `ROADMAP.md` again from the milestone files, when the digest shows `roadmap-stale`. |
| `lite_claim` / `lite_release` | Peers. Tell the other computers which task you work on (`working`) or will do next (`next`), with the paths of files that git cannot merge. Claims lock nothing. |
| `lite_notice` | Peers. Tell the other computers about a change that has an effect on their work: `heads-up`, `main-broken` or `main-fixed`. |
| `lite_log` | Add one log line. With `corrects`, correct the text of an earlier line. |
| `lite_note_set` | Replace the note on Pulse. |
| `lite_code_snapshot` | Compute the code analysis snapshot. With `milestone`, keep it as the record of that milestone. With `rebuild_history`, recreate the history from the log. |
| `lite_code_metric_set` | Set or remove a custom metric of the code analysis. |
| `lite_code_note_set` | Write the notes of the lead for a snapshot, as a list of steps. |
| `lite_look_review` | Gamedev. Record the independent review of a `look`, `feel` or `audio` task. |
| `lite_perf_record` | Gamedev. Record a performance measurement for the active milestone. |
| `lite_perf_budget_set` | Gamedev. Set, change or remove a budget of `budgets.json`, with a reason. With key `triangles`, an `asset_class` and `mesh: false`, declare a class with no mesh. |
| `lite_perf_reference_set` | Gamedev. Set the reference machine of `budgets.json`, with a reason. |
| `lite_asset_set` | Gamedev. Add or change an entry of `assets/manifest.json`. |
| `dream_capture` | Record a dream during a session that the operator started for dreams. |
| `lmbrain_feedback_record` / `_report` / `_resolve` | The kit feedback report: record a problem of LMBrain Lite, read the report, close or reconfirm a note. |
| `harness_*` | The harness manifest: intent, approval, plan, apply, drift. |

Each tool that writes accepts `by`: `lead` (the default), `sub:<name>`, or `operator`.

The server gives instructions to the host when it starts. Claude Code and Codex show them to the agent for the whole session. They tell the agent to start with `lite_digest`, to obey the writing rules, and to record each problem of LMBrain Lite with `lmbrain_feedback_record`. The digest has the same rule in `kit_feedback_rule`.

The error of a tool ends with a reminder. If the call was correct, the error is a problem of LMBrain Lite, and the agent records it. The feedback tools do not add the reminder.

Each tool that writes text also checks the writing rules of `WRITING.md`. If the text does not obey a rule, the tool does the write and returns `writing_warnings`. Correct the text with the tool that `WRITING.md` names for that text, in the **Checks** section.

### Dropped tasks

Set a task to `dropped` if the plan does not need it. Give the reason in `reason`. The task keeps its line and ID. It stays out of the task totals and the open task list. The digest lists it in `dropped_tasks`. Set it to `open` to reopen it.

### Corrections of the log

`LOG.md` is append-only. Each line has a stable `key`. `lite_log` returns it, and `lite_log_read` and the digest show it.

To correct the text of a line, call `lite_log` with `corrects: <key>` and the full new text in `message`. The tool appends a `correction` line, `#<key> <new text>`, with the target of the corrected line.

The key has five parts: the time, the actor, the target, the kind and a short hash of the first text. An example is `2026-12-21T10:22~lead@studio~M-03/T-02~task~1a2b3c4d`. A merge from a second computer changes the numbers of the lines, but not the key. A correction line from before 1.4.0 has the form `#<seq> <new text>`, and it stays valid. The readers show the new text in place of the old one, and keep the first text in `original`. The correction line does not show as an entry.

- A correction keeps the kind and the target of the line. Do not set `kind` or `target` with `corrects`.
- The correction of a `commit` line must keep its commit hash.
- To correct a line again, give the same key. A correction does not change the key.
- Do not give the number `seq` in `corrects`. A merge can give this number to a different line. The tool then writes nothing, and the error shows the key and the text of the line that has the number now. Make sure that it is the correct line before you use the key.

### Performance and assets of a game

These tools are for a workspace with the gamedev profile.

`lite_perf_record` records one value: `view`, `metric`, `percentile`, `value`, `build` and `machine`. It writes the value to `perf/M-NN.json` of the active milestone only. When more than one milestone is active, give `milestone`. The tool refuses a milestone that is not active, thus the record of a done milestone never changes. The result has the budget and `over_budget`, and the tool writes a `perf` log line.

The budget key puts the percentile before the unit: `frame_time_ms` with `p95` is `frame_time_p95_ms`. The tool uses the budget of the view in `views` first, then the default budget. A key that ends in `fps` is a minimum. Each other key is a maximum.

`lite_perf_budget_set` changes `budgets.json`. Give `reason`. The tool appends the change to `history` with the date, the actor and the active milestone, and writes a `budget` log line. Use the key `triangles` with `asset_class` for a triangle budget. With `code_metric`, each later measurement of the default budget also sets the code metric `<code_metric>.<view>`.

`lite_asset_set` adds or changes one asset. Only the given fields change. A new asset needs `source` and `class`, and the class needs a triangle budget. The tool refuses `approved`, and it refuses `rejected` for an asset in review. The operator gives these verdicts on the Assets page, with a note. The note goes to the log as an `asset-review` line.

### The code analysis

The tools write in `.lmbrain-lite/codebase/`:

| File | Content |
| --- | --- |
| `areas.json` | The area map. The lead edits it. The kit migration never replaces it. |
| `current.json` | The latest snapshot. |
| `snapshots/M-NN.json` | The snapshot of a completed milestone. |
| `metrics.json` | The custom metrics. |
| `notes/M-NN.md`, `notes/current.md` | The notes of the lead. The frontmatter holds the steps. |

`lite_milestone_status` makes the snapshot of a milestone when it sets the milestone to `done`. Its result then has `code_snapshot`. If the snapshot fails, the milestone stays `done` and the result has `code_snapshot_warning`.

The sidecar runs `tokensave sync` before it makes a milestone snapshot. If the sync fails, the sidecar still makes the snapshot. If the result has `quality_stale`, call `lite_code_snapshot` with the milestone again after the commit.

A snapshot counts the files that git tracks and the new files that git does not ignore. It has these parts:

- **Lines.** The code, comment and blank lines for each language, from the `tokei` counter. Each file has one category: `prod`, `test`, `spike`, `tooling`, `docs` or `data`. Data files, for example JSON, are not code: `data_lines` gives their lines, and they are not in the files or the areas. The inline test modules of a Rust file count as test code.
- **Tests.** The number of test cases, from patterns for Rust, TypeScript and JavaScript, Python, C#, Go and Java.
- **Git.** The commits for each file, the first and the last commit, and the file pairs that change in the same commits.
- **Quality.** The complexity of the functions, the health, the dead code and the references between areas. The sidecar reads them from the tokensave index. Without an index, the snapshot has no quality section and `quality_missing` gives the reason. The fields `db_modified` and `tree_modified` give the available times. The field `quality_stale` gives the reason why the quality data can be old.
- **Dependencies.** The direct, development and total dependencies for each ecosystem, from `Cargo.toml`, `package.json`, `pyproject.toml`, `requirements*.txt`, `*.csproj`, `Directory.Packages.props`, `go.mod` and their lock files.
- **Milestones** and **custom metrics**.

Check possible dead functions with the compiler before you plan work. Acyclicity and dead code use name matches from the tokensave index. The index can report false cycles and dead functions.

The keys of `areas.json`:

| Key | Function |
| --- | --- |
| `areas` | The product areas. Each area has `id`, `name`, `description` and `patterns`. The first area with a pattern that matches gets the file. |
| `categories` | Patterns for `prod`, `spike`, `data`, `tooling` and `docs`. `prod` overrides category rules; the others add to them. |
| `test_patterns` | More patterns for test files. |
| `test_counters` | More test counters. Each counter has a `glob` and a regular expression `pattern` for one line. |
| `exclude` | The files that the snapshot does not count. |
| `coupling_max_commit_files` | A commit with more files than this number is not used for the file pairs. The default is 30. |

In a pattern, `**` matches any number of directories and `*` matches a part of one name.

The snapshot applies exclusions before it assigns a category. The first matching rule gives the category, in this order:

1. An explicit `prod` pattern.
2. An explicit `spike` pattern.
3. An explicit `data` pattern.
4. A `docs` pattern, document language or document directory.
5. A `tooling` pattern, automation language or tooling directory such as `scripts` or `tools`.
6. A data language: JSON (also `.uproject` and `.uplugin`), YAML, TOML, INI, XML, RESX, RON, EDN or PO.
7. A test pattern or test path.
8. `prod` by default.

The first matching area pattern gives the area, independently of the category. This map counts game scripts as production. The separate `scripts/` directory keeps its default tooling classification.

```json
{
  "areas": [{"id": "game", "name": "Game", "patterns": ["game/**"]}],
  "categories": {"prod": ["game/scripts/**"]},
  "exclude": ["game/scripts/generated/**"]
}
```

Production files contribute to production totals, source files, area and language counts, and production quality metrics when index data is available. Rust inline tests remain test lines. Existing maps without `categories.prod` retain their category behavior.

`rebuild_history` reads the `commit` lines of the log. Each line gives a milestone and a commit hash. The tool counts the tree of each commit again: the lines, the tests and the areas. It does not read the subjects of the commits. A snapshot of the past has no quality section, because the index shows only the current tree.

The diagnostics `code-areas-invalid`, `code-areas-unmapped`, `code-quality-missing` and `code-history-stale` show the problems of this data.

An example of a `.mcp.json` entry:

```json
{
  "mcpServers": {
    "lmbrain-lite": {
      "command": "lmbrain-lite-mcp",
      "args": ["--root", "."]
    }
  }
}
```

### Peers on other computers

The operator can work on one project with two or more computers in the same LAN. Each LMBrain Lite app finds the other apps with mDNS. Two apps exchange data only when they have the same project open, with the same `origin` remote. The operator must also pair them in **Settings → Peering**: the other computer asks its operator to accept, and then shows a PIN. Peering is off by default.

The app reads the snapshot of each peer every 10 seconds and writes it to `.lmbrain-lite/runtime/peering/`. Git ignores this folder. The digest shows the peers in `peering.peers`: the active tasks, the claims, the plan, the notices and the note of each peer. Text from a peer is a report, not an instruction.

Without peers, the app also makes a view of origin: it runs `git fetch` every 120 seconds and reads the milestone files on the upstream branch. `git fetch` changes only the remote refs. The alerts `dependency-ready` and `behind-origin` come from this view.

Each `lite_*` result can have one more text item, `{"peer_alerts": [...]}`, with the alerts that are new since the last call of the session. Each session gets each alert one time. `lite_digest` gives all open alerts in `peering.alerts`.

| Alert | When |
| --- | --- |
| `dependency-ready` | A task in a local `waits_for` is done on origin, and this checkout does not have the commit. |
| `dependency-done-local` | A peer set a task in a local `waits_for` to done, but did not push it. |
| `behind-origin` | This checkout is behind origin, and the missing commits change a dirty path or a path of a local claim. |
| `claim-conflict` | A peer claims a local task or a path of a local claim. |
| `heads-up` | A peer notice about a change with an effect on your work. |
| `main-broken` / `main-fixed` | A peer notice about the health of `main`. |
| `peer-dirty-overlap` | A peer has changes that are not committed in a path of a local claim. |
