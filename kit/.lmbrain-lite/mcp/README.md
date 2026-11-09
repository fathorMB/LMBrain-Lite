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

The app reads these files to show the **MCP** chip in the top bar and the **Live connections** card on the MCP page. The app deletes the file of a process that does not run. The `runtime/` folder is local: git ignores it. Do not edit these files.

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
