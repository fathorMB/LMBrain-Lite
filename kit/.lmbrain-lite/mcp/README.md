# MCP registration

When the LMBrain Lite app opens a workspace, it registers two MCP servers **automatically**.

## The `lmbrain-lite` server

The `lmbrain-lite-mcp` server operates on this repository only.

- **Claude Code** and **Diorama**: the app writes a `lmbrain-lite` entry in the `.mcp.json` at the root of the workspace. The entry points to the binary with `--root <workspace>`. Both hosts read the same file with the same format, so the app writes it one time.
- **Antigravity**: when the app finds an installation, it adds the same entry to the global `mcp_config.json` of the user.

A session in a git worktree gets its own `.mcp.json` in the worktree. The `--root` in that file points to the main tree. For a sub-agent, the entry also declares `LMBRAIN_SUBAGENT`. Some hosts give an MCP server only the values in its entry. With this variable, the rule of one level of dispatch also applies on those hosts. The file of the main tree never has this variable.

The app finds the command in this order: `LMBRAIN_MCP_BIN`, a binary in the directory of the app, then `PATH`.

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

## Tools of the `lmbrain-lite` server

| Tool | Function |
| --- | --- |
| `lite_digest` | Read this first. The summary of the project: milestones, the active milestone, open and blocked tasks, the last log lines, the note, the diagnostics and the writing rules. |
| `lite_roadmap` | All milestones with all their tasks. |
| `lite_log_read` | The newest log lines. |
| `lite_memory_list` / `_get` | Read the summaries of Project Memory, or one full record. |
| `lite_memory_remember` | Make or update a record, with evidence, about an examined external Git repository. Only for the lead. |
| `lite_memory_archive` | Archive a record and keep its history. Only for the lead. |
| `lite_milestone_create` | Make a new `proposed` milestone with tasks. |
| `lite_milestone_status` | Change the status of a milestone. Only the operator can set `approved`. |
| `lite_milestones_reorder` | Set the priorities. |
| `lite_task_add` | Add a task to a milestone. |
| `lite_task_set` | Set a task to open, done, or blocked (with a reason). |
| `lite_log` | Add one log line. |
| `lite_note_set` | Replace the note on Pulse. |
| `lite_subagent_request` | Ask the operator to dispatch a sub-agent for one job with clear limits. Give the task, the brief, the files, the exit criterion and the tier. The app selects the model from the tier. With `rework_of`, the rework goes to the sub-agent that did the work. |
| `lite_subagent_list` | All sub-agent requests. For each request: the state, the session, the host and the model. Also the reason of a decline, the review state, and for a rework the route and `context_reused`. |
| `dream_capture` | Record a dream during a session that the operator started for dreams. |
| `lmbrain_feedback_record` / `_report` / `_resolve` | The kit feedback report. |
| `harness_*` | The harness manifest: intent, approval, plan, apply, drift. |

Each tool that writes accepts `by`: `lead` (the default), `sub:<name>`, or `operator`.

Each tool that writes text also checks the writing rules of `WRITING.md`. If the text does not obey a rule, the tool does the write and returns `writing_warnings`. Correct the text with a second write.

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
