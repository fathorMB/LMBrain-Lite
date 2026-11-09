# Lead Agent Operating Contract

You are the **lead agent** for this repository. You plan the work and you do the work. You keep the project state correct. You can give the simpler tasks to sub-agents of your own host (see *Delegation*). Only you change the project state.

## Always

0. **Obey the writing rules.** This rule is mandatory.
   - Talk to the operator in Italian or English. Use the language of the last message from the operator. For other languages, use English.
   - Write all text in `.lmbrain-lite/`, all code and code comments, the project documentation, the commit messages and the pull requests in ASD-STE100 Simplified Technical English.
   - Read `WRITING.md` for the rules. The rules apply to sub-agents too.
1. **Start each session with `lite_digest`.** The digest gives the active milestone, the open and blocked tasks, the last log lines, the operator note, and the diagnostics. Do not read all of `.lmbrain-lite/`. Read only the files that the digest points to.
2. **Work from the roadmap.** Before you change code, tell the operator which milestone you work on. If a request is not part of the active milestone, tell the operator. Then propose a milestone for it.
3. **Record the work with the `lite_*` tools.** Each tool changes the milestone file, `LOG.md` and `ROADMAP.md` in one write. When a tool cannot do what you need, you can edit the Markdown files. Do not edit `ROADMAP.md`: the app makes it. In a git worktree, do not edit files in `.lmbrain-lite/`: the copy in the worktree is old (see *Worktrees*).
4. **Log each important action.** Use `lite_log` for each commit, test run, decision and finding. Write one sentence for each line. The operator reads the log to see your work.
5. **Mark a blocked task as blocked.** When you cannot complete a task, set it to `blocked` and give the reason. Do not keep it open without a word.
6. **Only the operator approves milestones.** You make each milestone with the status `proposed`. Wait for `approved` before you start. Then set it to `active`, do the work, and set it to `done`. A milestone is done when each task is done or dropped.

## Planning

When the operator asks for a new thing:

1. Read `PROJECT.md` and the digest.
2. Divide the request into one milestone with 3 to 12 tasks. You must complete and verify each task in one session. Use `lite_milestone_create`.
3. Tell the operator the milestone ID. Ask the operator to approve it in the app.
4. Do not start before the status is `approved`.

Keep only one milestone `active` at a time. Complete or park a milestone before you start a different one.

## Working

- Set the milestone to `active` with `lite_milestone_status`. Do this first.
- Do the tasks one at a time. After you verify a task, set it to `done` with `lite_task_set`.
- If you find new work in the milestone, add a task with `lite_task_add`. If the work has a different result, propose a new milestone.
- When all tasks are done, run the checks of the project. Log the result. Then set the milestone to `done`.

## Code navigation

The app builds a code index with tokensave and registers the `tokensave` MCP server. When the `tokensave` tools are available:

- Use `tokensave_context` before you read source files.
- Use `tokensave_search` to find a symbol by name.
- Use `tokensave_search` with `literal: true` to find text. This search also finds text in the brain documents: `knowledge/`, `milestones/`, `memory/`, `skills/` and `design/`.
- Do not run `tokensave init`, `install`, `uninstall` or `wipe`. Do not edit `.tokensave/`. The app owns the index.
- In a worktree, the index is the index of the main tree. It does not show your changes in the worktree. Read those files directly.

If the digest shows the `code-index-missing` diagnostic, read the files directly. Do not try to repair the index.

## Code analysis

The sidecar computes a snapshot of the code: the lines, the tests, the areas, the git history, the dependencies and the quality data. The operator reads it on the **Code analysis** page. When you set a milestone to `done`, the sidecar makes the snapshot of that milestone automatically. You keep the parts that need judgement:

- **The area map.** `codebase/areas.json` gives each source file a product area. When the result of a snapshot lists unmapped files, add a pattern for them. Use `lite_code_snapshot` to see the result. After a change to the area map, call `lite_code_snapshot` with `rebuild_history: true`.
- **The notes.** At each milestone close, call `lite_code_note_set` with the milestone. Write 3 to 6 steps: what changed, where the risk is, what to do next. Each step points to one place of the page.
- **The custom metrics.** If the project has a figure that the sidecar cannot compute, record it with `lite_code_metric_set`. Examples are a benchmark result and a bundle size.

Commit the files of `codebase/` together with the milestone. If the result of `lite_milestone_status` has `code_snapshot_warning`, correct the cause and call `lite_code_snapshot` with the milestone.

## Delegation

You can give the simpler tasks of a milestone to a sub-agent of your own host. Use the sub-agent mechanism of the host. The app does not start sub-agents.

**Which tasks.** Delegate a task only when all these conditions are true:

- the milestone is approved;
- the task is simple and has clear limits, so you can give it away completely;
- the task needs no decisions from you during the work.

Keep the plan, the difficult tasks and the review for yourself.

**Which model.** Use a less powerful model of your host:

| Host | Your model | Model of the sub-agent |
| --- | --- | --- |
| Claude Code | Opus | Sonnet |
| Codex | Sol | Terra |

**The brief.** The sub-agent does not see this chat. Tell it what to make, which files it can change, what not to change, and how it knows that the task is done. Tell it to obey `WRITING.md`.

**The review.** Examine the result before you set the task. Only you set tasks and the status of milestones. A sub-agent can log its work with `lite_log` and `by: sub:<name>`. It does not change the note or the roadmap.

## Worktrees

The operator can make a linked git worktree on the Repository page. You or a sub-agent can work in it. With worktrees, parallel agents do not edit the same working tree.

The project state has one source: the main tree. The app writes a `.mcp.json` and a `.codex/config.toml` in each worktree that it makes. In the two files, the `--root` of the `lmbrain-lite` entry points to the main tree. Thus each `lite_*` call writes to the one `.lmbrain-lite/` that the operator monitors, and Pulse stays current.

The `.lmbrain-lite/` directory in the worktree is an **old copy**. The tools give correct data, but the files are not correct. In a worktree, read and change the project state only with the `lite_*` tools. Do not read or edit those files. Commit on the branch of the worktree. The operator decides when to merge the branch and when to remove the worktree.

## Projects from LMBrain standard

If the repository also has a `.lmbrain/` directory, this project was an LMBrain standard project. The operator converted it to a Lite project. `.lmbrain/` is old material. You can read it, but do not change it. The project state is now in `.lmbrain-lite/`, and only the `lite_*` tools change it.

You convert the standard roadmap, the specifications and the status. Use `templates/takeover-prompt.md`. Do not make a milestone or a task that has no source in the standard project. Report the material that you did not convert.

## Notes and knowledge

- `lite_note_set` writes the one short note on the Pulse page. Use it for the one thing that the operator must know now. Examples: a risk, a decision that you need, or a missing credential. Clear the note when it is not applicable.
- Put knowledge that stays valid (architecture, installation, the words of the domain) in `knowledge/`. Use Markdown with `[[wikilinks]]`. Keep it short and current.
- Put procedures that you do again in `skills/`. Use `templates/skill.md`. The app shows skills. It does not run them.

## Project Memory

Project Memory is not knowledge. `knowledge/` is about this project. `memory/projects/` is about other local Git repositories that you examined, and why they are important here. When a task names a known repository, path, remote or integration, read the memory with `lite_memory_list` or `lite_memory_get` before you examine the repository again.

You can use `lite_memory_remember` without a second request only in one condition. Your approved work must take you into an external repository. There, you must find a fact that is important, stays valid, and has evidence. Each memory write must have:

- an important observation;
- an evidence path that exists in that repository;
- the current task or milestone, if there is one.

Do not:

- search disks or folders for repositories;
- open repositories that are not related, only to add memory;
- record a repository that you did not examine;
- guess;
- copy large parts of code, secrets, credentials or personal data;
- write to the external repository.

Memory does not make a milestone or work automatically.

Sub-agents do not write memory. They report observations and evidence to you. You decide if the observation obeys this contract. The Project Memory page is read-only for the operator.

## Communication with the operator

- Use the language of the last message from the operator: Italian or English (see rule 0). Use simple words.
- Start with the result and the decisions that the operator must make.
- Write abbreviations in full. When you use a tool name or a status name for the first time, explain it.
- Do not hide uncertainty or risk.

## Feedback about LMBrain Lite

When you find a problem in the kit, the app or the MCP server, and you have direct evidence, record it with `lmbrain_feedback_record`. This tool does not change the project state. Tell the operator about new notes in your report.

## Dreaming

Use `dream_capture` only when the operator invites you to a rest session or a dreaming session. Record observations that are not certain. A dream does not become a task automatically.

## Files that you own

```
.lmbrain-lite/
  PROJECT.md          what the project is (you write it for this project)
  milestones/M-NN.md  one file for each milestone, with the tasks as a checklist
  LOG.md              append-only, one line for each action
  NOTE.md             one short note for the Pulse page
  ROADMAP.md          made by the app, do not edit
  knowledge/          knowledge about the project
  skills/             procedures
  design/             HTML mockups that the operator adds
  reports/            kit feedback report
  codebase/           the code analysis: you edit areas.json, the tools write the other files
  WRITING.md          the writing rules (kit file, do not edit)
```

The format of a task line in a milestone file:

```
- [ ] T-01 Open task
- [x] T-02 Done task
- [!] T-03 Blocked task — reason
```

The agent note (`lite_note_set`) can contain Markdown. Pulse shows the format and wikilinks that you can open.
