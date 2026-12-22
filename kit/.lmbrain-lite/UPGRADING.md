# Upgrading the kit

The file `.lmbrain-lite/VERSION` of your project gives the version of its kit. The About page of the app shows that version and the version of the kit in the app.

When the kit of your project is older than the kit in the app, Pulse offers an assisted upgrade. An update of the app does not migrate your projects automatically.

## Upgrade from Pulse

1. Read the `CHANGELOG.md` of the kit in the app. Read the versions between your version and the version of the app.
2. Open the project in the app and examine the **Project kit** card on Pulse. The card shows:
   - the versions;
   - the number of files to replace;
   - the files with local changes;
   - the files that the app cannot compare with a recorded baseline or with a released kit.

   The app compares each file with the baseline and with the copies of the released kits. It ignores the line endings.

3. If the plan has no changed files and no files without a baseline, select **Migrate now**, then **Yes, migrate the kit**.
   - The app prepares the new kit before it replaces the live directory.
   - It keeps the old kit in `.lmbrain-lite-backup-<timestamp>` in the same directory.
   - After the upgrade, it updates `VERSION` and the baseline.
4. In these conditions, select **Copy migration prompt** and paste it into the agent in your terminal:
   - files have local changes;
   - files have no baseline;
   - the app cannot make the preview.

   The agent compares the files and keeps your changes. Do not think that a file without a baseline is safe to replace.

The app migration keeps the state that the project owns. If the kit of the project is newer than the kit in the app, update the app. Do not downgrade the kit. If the app cannot read a version, use the migration prompt to examine the problem before you change it.

## Upgrade to 1.4.1

The migration to 1.4.0 did not replace `.gitattributes`. Thus a project that you migrated to 1.4.0 can be without the merge rules for `LOG.md` and `ROADMAP.md`. The migration to 1.4.1 replaces the file.

- If you changed `.lmbrain-lite/.gitattributes`, the preview shows a local change. Use the migration prompt, and keep the two merge rules.
- If you work with two computers, commit and push the new file. Then pull it on the other computer.

`lite_log` now takes the `key` of a line in `corrects`, not the number `seq`. A number writes nothing, and the error gives the key. If a project skill or a note tells to use `seq`, change it.

In a gamedev project, the review checklist now has one section for each kind of task: look, feel and audio. The project owns `look/checklist.md`, thus the migration does not change it. Do these steps by hand. The paths start at `.lmbrain-lite/`:

1. Copy the sections *Feel classes* and *Audio classes* from `profiles/gamedev/overlay/look/checklist.md` into `look/checklist.md`.
2. Change the title *General classes* to *Look classes*. Copy the first paragraph of the new file also.
3. Keep your project classes. Write the kind after each one.

Without these sections, the lead continues to use the old classes for a sound.

The code analysis now counts data files, for example JSON, YAML and TOML, separately from the code. The production code, the test code and the source files can thus decrease in the next snapshot.

- If you excluded data files in `codebase/areas.json` only to correct the code figures, you can remove these patterns.
- If a data file is a part of the product code, add its pattern to `categories.prod`.
- The app does not compare the lines of an old snapshot with the lines of a new one. A snapshot that has only lines gets the new rule with `rebuild_history: true`.

In a project with C or C++ code, the next snapshot can also show a different health score. The list of dead functions and the references between areas can change too. A declaration and its definition are now one function, and a call counts only when the source file includes a declaration of its target.

## Upgrade to 1.4.0

The migration replaces `AGENT.md`, `mcp/README.md`, `.gitattributes` and the unchanged kit skills. Nothing in the project state changes.

- `.gitattributes` now keeps the lines of the two sides of `LOG.md` at a merge, and keeps the local `ROADMAP.md`. The app writes the merge driver of `ROADMAP.md` to `.git/config` when it opens the project.
- If you work with two computers on the project, set the same `origin` remote on the two checkouts. Then pair the two apps in **Settings → Peering**. Peering is off by default.
- If a project skill is a changed copy of a kit skill, add the new sentences of `asset-intake`, `perf-measure` and `visual-review` by hand.

## Upgrade to 1.3.1

The migration prompt of the earlier versions did not list `profiles/` and `.gitignore`. Thus a kit that an agent migrated with that prompt can be without the gamedev templates. The migration to 1.3.1 adds the missing files.

`lite_profile_set` now stops before it writes when a gamedev template is missing. Migrate the kit, then call the tool again.

## Upgrade to 1.3.0

Version 1.3.0 separates the kit skills from the project skills. A kit skill has `source: kit` in its frontmatter. The gamedev profile copies kit skills into `skills/`: the skills of the engine and `visual-review.md`.

- The migration replaces a kit skill that the project did not change. The baseline records its digest.
- The preview shows a changed kit skill as a local change. Then use the migration prompt. The agent merges the change with you.
- The migration never changes a skill without `source: kit`.

A 1.2.0 gamedev project has kit skills without the marker. The migration compares each copy with the skill of the released kits. If the copy is equal to a released skill, the migration replaces it with the new kit skill. If the copy is different, the preview shows a local change.

Do not edit a kit skill to adapt it for the project. Make a project skill with a different name.

Version 1.3.0 also adds the engine `unreal` to the gamedev profile.

## Upgrade to 1.2.0

Version 1.2.0 adds kit profiles. A project without `PROFILE.json` stays standard. For a project with `profile: gamedev`, the migration adds `GAMEDEV.md` and the gamedev structure from the templates in `profiles/gamedev/`.

The migration adds missing project-owned templates but never replaces `knowledge/game-design.md`, `look/references/`, `look/approved/`, `budgets.json`, `assets/manifest.json` or `scenes.md`. Local captures stay in `look/captures/`, which Git ignores.

A standard game project needs two steps to use the gamedev kit:

1. Migrate the standard kit to 1.2.0 or later with the **Project kit** card on Pulse.
2. Select **Convert to the gamedev kit** on the same card. Paste the copied prompt into the agent in your terminal.

The second step appears only when the project kit is 1.2.0 or later and its profile is standard. The agent calls `lite_profile_set`, then converts the existing design, art, captures, scenes, performance values and game rules. It asks you to confirm the reference pictures. It gives you a report of converted and unconverted material.

## Upgrade to 1.0.0

Version 1.0.0 removes the sub-agent dispatch of the app. The migration deletes these paths from the kit of the project:

- the directory `subagents/`, with the request files;
- `templates/subagent-brief.md` and `templates/carve-out-prompt.md`.

The migration adds a line to the log. Git and the backup keep the files.

If a request in `subagents/` has the state `dispatched`, the migration stops and gives the ID of the request. Complete the review of that work. Then set `state: closed` in the file of the request, or close the request in the app version that dispatched it. Then migrate again.

Version 1.0.0 also removes the Sessions page, the Browser page and the `diorama` host. If `HARNESSES.json` declares `diorama`, or `browser_mcp` with `mode: app-hosted`, the Environment page shows an error that names the section to delete. The app does not change `HARNESSES.json`. Edit the file.

Version 1.0.0 supports two hosts: Claude Code and Codex.

- Codex is a host again. The app writes `.codex/config.toml` at the root of the workspace. In `HARNESSES.json`, the host `codex` is valid again.
- Antigravity is not a host. The app does not write the `lmbrain-lite` entry in the Antigravity configuration. The app does not delete an entry that an earlier version wrote. You can remove the entry manually: open `~/.gemini/antigravity/mcp_config.json` and `~/.gemini/config/mcp_config.json`, and delete `lmbrain-lite` from `mcpServers`.

## Manual procedure

Use these steps to upgrade the kit manually or with an agent. First, make a backup of the kit of the project.

1. Read `CHANGELOG.md` in the kit of the app. Read the versions between your version and the version of the app.
2. Copy the kit files that you did not change over the copies in your project:
   `AGENT.md`, `WRITING.md`, `OPERATOR.md`, `README.md`, `UPGRADING.md`, `CHANGELOG.md`, `.gitignore`, `.gitattributes`, `templates/*`, `profiles/*`, `mcp/README.md`, `milestones/README.md`, `knowledge/README.md`, `skills/README.md`, `design/README.md`, `reports/README.md`, `memory/README.md`.

   Copy `profiles/` with all its subdirectories, also in a standard project. `lite_profile_set` reads the gamedev templates from it.

   The kit owns `memory/README.md`. The project owns each memory record in `memory/projects/`. Keep these records without changes.

   For a gamedev project, also copy each kit skill that you did not change. A kit skill has `source: kit` in its frontmatter. Copy it from `profiles/gamedev/engines/<engine>/skills/` or `profiles/gamedev/overlay/skills/`.

3. Do not replace these files: `PROJECT.md`, `milestones/M-*.md`, `LOG.md`, `NOTE.md`, the pages in `knowledge/`, the procedures in `skills/` without `source: kit`, `reports/lmbrain-kit-feedback.md`, `HARNESSES.json`.
4. For 1.0.0 or later, delete `subagents/`, `templates/subagent-brief.md` and `templates/carve-out-prompt.md`. First read *Upgrade to 1.0.0*.
5. Set `VERSION` to the version of the kit in the app.
6. Open the workspace in the app. If a file is missing, Pulse shows a diagnostic.

A manual upgrade does not write `.kit-baseline.json`, and you do not have to write it. The next preview compares each file with the copies of the released kits. Thus a file that you copied from a released kit does not show as a local change.

The kit of the app is in the installation directory of the app, in `kit/.lmbrain-lite/`. On Windows, for the installer for one user: `%LOCALAPPDATA%\Programs\LMBrain Lite\kit\.lmbrain-lite\`.

### The code analysis

Version 1.0.0 adds the directory `codebase/`. The migration makes `codebase/areas.json` with an empty area map. It does not change an area map that is there.

The first snapshot is made when the lead calls `lite_code_snapshot`, or when a milestone goes to `done`. No more steps are necessary.

If the project has its own script for code statistics, do these steps to replace it:

1. Move the area list of the script into the `areas` key of `codebase/areas.json`. Each area keeps its `id`, `name`, `description` and `patterns`.
2. Put the folders of experiments in `categories.spike`. Put the build and support files that are not in `scripts/`, `tools/` or `.github/` in `categories.tooling`.
3. Record the figures that only the project can compute with `lite_code_metric_set`. An example is the number of chapters of a manual.
4. Call `lite_code_snapshot` with `rebuild_history: true`. The tool makes one snapshot for each milestone that has a `commit` line in the log. A milestone without a `commit` line is listed in the result as skipped.
5. Compare the totals with the totals of the script. Then delete the script and its data files.

Small differences are usual, because the line counters are different:

- The kit counts more languages than a list of file extensions.
- The kit counts the Markdown text as comment lines, not as code lines.
- The kit also counts the new files that git does not track.
- The kit reads the manifests in all the directories. Thus the dependency totals include the experiments.
