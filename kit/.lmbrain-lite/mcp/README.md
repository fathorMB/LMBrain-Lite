# MCP registration

The repository-scoped `lmbrain-lite-mcp` server is registered **automatically** when the LMBrain Lite app opens a workspace.

- **Claude Code**: `.mcp.json` at the workspace root gets a `lmbrain-lite` server entry pointing at the binary with `--root <workspace>`.
- **Codex**: `.codex/config.toml` gets `[mcp_servers.lmbrain-lite]`, and the workspace is trusted in the user's Codex config.
- **Pi**: `.pi/mcp.json` gets the same entry.

The command resolves via `LMBRAIN_MCP_BIN`, then a binary next to the app executable, then `PATH`.

## Tools

| Tool | Does |
| --- | --- |
| `lite_digest` | Read first. Project summary: milestones, active milestone, open and blocked tasks, latest log, note, diagnostics. |
| `lite_roadmap` | Every milestone with its full task list. |
| `lite_log_read` | Newest log lines. |
| `lite_milestone_create` | New `proposed` milestone with tasks. |
| `lite_milestone_status` | Move a milestone. `approved` is operator-only. |
| `lite_milestones_reorder` | Set priorities. |
| `lite_task_add` | Add a task to a milestone. |
| `lite_task_set` | Set a task open, done, or blocked (with reason). |
| `lite_log` | Append one log line. |
| `lite_note_set` | Replace the Pulse note. |
| `dream_capture` | Capture a dream during an invited session. |
| `lmbrain_feedback_record` / `_report` / `_resolve` | Kit feedback report. |
| `harness_*` | Harness manifest intent, approval, plan, apply, drift. |

Every writing tool accepts `by`: `lead` (default), `sub:<name>`, or `operator`.

Example `.mcp.json` entry:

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
