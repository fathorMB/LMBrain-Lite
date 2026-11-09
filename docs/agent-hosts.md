# Agent Hosts

LMBrain Lite does not start agents. The operator starts the agent host in a terminal, and the app gives that host the `lite_*` tools through local configuration files and the `lmbrain-lite-mcp` server.

Claude Code is the supported host. Antigravity is registered, but it starts from its own IDE. The Codex and Pi hosts were removed in 0.2.0 (#19). The agent sessions in the app, the Ollama route and the `diorama` host were removed in 1.0.0 (#30).

## Start the lead

1. Open the repository in LMBrain Lite. The app writes `.mcp.json` and the `AGENTS.md` block.
2. Open a terminal at the root of the repository and run `claude`.
3. Give the agent `.lmbrain-lite/templates/lead-bootstrap-prompt.md`.

The lead can give the simpler tasks to a less powerful model of its own host, with the sub-agent mechanism of the host. The app does not dispatch sub-agents (#29). See *Delegation* in `kit/.lmbrain-lite/AGENT.md`.

## Claude Code

When a workspace is opened, LMBrain writes or updates `.mcp.json` in the workspace root. The file registers the `lmbrain` MCP server:

```json
{
  "mcpServers": {
    "lmbrain": {
      "command": "lmbrain-lite-mcp",
      "args": ["--root", "<workspace>"]
    }
  }
}
```

The command is resolved from:

1. `LMBRAIN_MCP_BIN`;
2. the bundled Tauri sidecar next to the running app executable;
3. an `lmbrain-lite-mcp` binary next to the running app executable;
4. Cargo workspace build outputs (`target/debug/lmbrain-lite-mcp` or
   `target/release/lmbrain-lite-mcp`, with `.exe` on Windows);
5. `lmbrain-lite-mcp` on `PATH`.

When a concrete binary is discovered, LMBrain writes that absolute path into
`.mcp.json`. Thus the entry does not depend on the `PATH` of the terminal
where the operator starts Claude Code. If LMBrain cannot discover the binary
automatically, set `LMBRAIN_MCP_BIN` before starting the app.

Installer builds bundle `lmbrain-lite-mcp` as a Tauri sidecar, so new workspaces
should receive an absolute command path without requiring a separate PATH setup.
If automatic discovery would otherwise fall back to bare `lmbrain-lite-mcp`, LMBrain
preserves an existing absolute `.mcp.json` command while that file still exists.

The write is best-effort and idempotent.

## tokensave (Code Index, 0.2.3)

tokensave is not a host. It is a second MCP server that the app registers for Claude Code, in the same `.mcp.json`. The app uses the tokensave binary that is installed on the machine. It does not bundle, download, upgrade or configure tokensave globally, and it never runs `tokensave install`.

**Where the binary is.** The app looks in this order: the machine-local *tokensave path on this machine* (Settings → General, or the Code Index card), the `PATH` of the app, then the usual install locations (`~/.cargo/bin`, the Scoop shims, `/opt/homebrew/bin`, `/usr/local/bin`). The probe runs `tokensave --version`. A version below 7.16.0 is *outdated*. When the binary is missing or outdated, the card shows the install or upgrade commands for the platform, the path field, and **Check again**.

**The index.** On workspace open, in the background:

1. `tokensave init --no-git-hook` when `.tokensave/tokensave.db` does not exist. stdin is null, so init does not ask questions. It writes `.tokensave/` into `.git/info/exclude`.
2. A merge of the brain scope into `.tokensave/config.json`. The merge only appends to `force_include` and `exclude`. It keeps all other values. An invalid file stays untouched, and the state is *failed*.
3. `tokensave sync`.

Each process gets `TOKENSAVE_UPDATE_CHECK=off`. **Rebuild index** runs `sync --force`. After that, the server keeps the index current: it syncs when it starts and before tool calls. The app never deletes `.tokensave/`.

**The entry.**

```json
"tokensave": {
  "command": "<absolute tokensave path>",
  "args": ["serve", "--path", "<absolute main-tree root>"],
  "env": { "TOKENSAVE_UPDATE_CHECK": "off" }
}
```

The app owns an entry only when it has this exact form. It writes the entry when the index exists, in the main tree and in each worktree, with `--path` on the main tree. It removes its entry when the Code Index is off or the index is missing. It never changes or removes an entry of a different form, for example one from `tokensave install`. The harness planner keeps the entry, because it rewrites only its own keys.

**Telemetry.** tokensave uploads an anonymous daily counter by default. The switch (`upload_enabled`) is in the global tokensave configuration of the user. The app does not change it. The setup guide gives `tokensave disable-upload-counter`.

**Antigravity** does not get the entry in this release.

## Antigravity

Antigravity discovers MCP servers only through a user-global `mcp_config.json`;
it has no project-level MCP configuration. When a workspace is opened, LMBrain
merges the `lmbrain` entry into every Antigravity config location that already
exists:

- `~/.gemini/antigravity/mcp_config.json` — the Antigravity IDE (1.x) layout
  (`%USERPROFILE%\.gemini\antigravity\mcp_config.json` on Windows);
- `~/.gemini/config/mcp_config.json` — the Antigravity 2.0 unified CLI+IDE
  layout.

The entry uses the same stdio shape as the other hosts:

```json
{
  "mcpServers": {
    "lmbrain": {
      "command": "lmbrain-lite-mcp",
      "args": ["--root", "<workspace>"]
    }
  }
}
```

Behavior and limitations:

- The write is best-effort, idempotent, and merge-preserving: unrelated servers
  (including `serverUrl`-based remote entries) and unknown keys are never
  touched. When both layouts exist, both are updated so IDE and CLI stay
  consistent.
- LMBrain only writes where an Antigravity installation is already detectable
  (the config file or its parent directory exists). It never creates
  `~/.gemini` for users without Antigravity. `LMBRAIN_ANTIGRAVITY_HOME`
  overrides the home directory for tests and non-standard installs.
- Because the configuration is user-global, the single `lmbrain` entry points
  at the **most recently opened LMBrain workspace**. Opening another workspace
  re-targets the entry; only one workspace at a time is registered with
  Antigravity.
- Antigravity sessions are launched only from the Antigravity IDE. LMBrain
  adds no Antigravity session entry, does not probe or update the IDE, and the
  governed `.lmbrain-lite/HARNESSES.json` environment does not yet include an
  Antigravity host adapter.
- Project orientation works through the root `AGENTS.md` pointer block that
  LMBrain already scaffolds; Antigravity reads `AGENTS.md` natively, so
  sessions can reach `.lmbrain-lite/AGENT.md`, `CONTRACT.md`, `QUALITY.md`, and the
  context-pack MCP tools without further setup.
- No project-local file is generated for Antigravity, so there is nothing new
  to gitignore.

## User-level harness lifecycle

The Settings → Harnesses tab manages only the agent CLI itself, not project packages or authentication. It probes the exact resolved executable with `--version` and exposes these explicitly confirmed self-update commands:

- Claude Code: `claude update`

LMBrain passes fixed argv directly to the resolved executable, runs outside the workspace, never elevates privileges, and never guesses npm/Homebrew/native ownership. Only one update may run at a time. Close the Claude Code that runs in your terminal before you update it. A zero updater exit is not sufficient: LMBrain probes the executable again and reports the verified before/after version and path. Missing harnesses receive official installation guidance but are not installed automatically.

## Governed project harness environment

The optional `.lmbrain-lite/HARNESSES.json` is the source of project intent. Its strict schema permits the enabled host (`claude-code`), portable required-tool identifiers, non-secret environment values, and supported LSP requirements. It rejects unknown fields, secret-like keys, commands, scripts, hooks, absolute paths, traversal, oversized input, and host-incompatible capabilities.

A manifest that still declares a host a previous release supported (`diorama`, dropped in 1.0.0; `codex` or `pi`, dropped in 0.2.0; `open-code`, dropped earlier) does not fail as a generic unknown field. Validation reports one issue per removed host that names it, the `hosts.<key>` section to delete, and the version that dropped it. The app reports; the operator edits. Nothing is rewritten on their behalf.

The Environment page in the sidebar shows the effective configuration, deterministic native-file plan, approval state, and drift — strictly read-only. Since 4.0.2 (#87) the Project Lead manages the whole lifecycle through the MCP server: `harness_config_set` proposes the manifest, `harness_plan_preview` shows the exact native-file plan, `harness_manifest_approve` approves the previewed canonical digest for this machine/workspace identity, `harness_config_apply` materializes it, and `harness_approval_revoke` withdraws the approval. Apply uses a shared mutation lock, staged multi-file replacement, structural ownership, rollback, and machine-local applied-content hashes for drift detection (`harness_drift_status`). Approve and apply are digest-bound — a manifest that changed since the preview is refused — and every action is audited with its actor in `.lmbrain-lite/HARNESSES.audit.jsonl`.

## Governed browser capability

`HARNESSES.json` host configurations for Claude Code may declare a typed, allow-listed browser capability:

```json
{ "browser_mcp": { "provider": "playwright", "mode": "isolated", "headed": true } }
```

The schema accepts only the `playwright` provider and the `isolated` mode; commands, arguments, URLs, environment variables, and browser-profile paths are rejected as unknown fields. The host adapter derives a fixed `.mcp.json` entry (`mcpServers.lmbrain-browser`) from the profile and never serializes agent-supplied strings:

- `isolated`: `node node_modules/@playwright/mcp/cli.js --isolated --browser chromium` (`--headless` appended when `headed` is `false`). The provider spawns its own throwaway Chromium in its own OS window; the app never sees it.

The `app-hosted` mode and the Browser page were removed in 1.0.0 (#30). A manifest that still declares `mode: app-hosted` gets a named error that tells the operator to use `isolated` or to delete the `browser_mcp` section. The app does not rewrite the manifest.

The sidecar has no browser tools: it is stateless and file-only. Playwright is the automation engine.

**Operator provisioning is a prerequisite; LMBrain never installs anything.** Before approving a manifest that declares the capability:

```bash
npm install --save-dev --save-exact @playwright/mcp
```

```bash
npx playwright install chromium
```

The plan preview reports discovery-only readiness (package presence and version under the project-local `node_modules`, and a best-effort Chromium runtime probe honoring `PLAYWRIGHT_BROWSERS_PATH`). A missing prerequisite marks the capability `failed` and the host not ready; absence is never reported as active. The same digest approval, atomic apply, preservation, rollback, and drift rules that govern the rest of the manifest apply to the browser entry, and dropping the capability from an approved manifest removes only the LMBrain-owned `lmbrain-browser` entry.

Privacy boundary: the `isolated` mode runs an isolated browser context. It does not attach to the operator's personal browser or profile, it does not inject secrets, and it never exposes a remote-debugging endpoint. Chrome DevTools MCP and attachment to the operator's own browser remain out of scope. Hosts other than Claude Code reject the capability.

## AGENTS.md

LMBrain scaffolds a concise managed block in root `AGENTS.md` so any host that reads `AGENTS.md` natively (Antigravity does) discovers the Lite contract. The block points to `.lmbrain-lite/AGENT.md` and names the `lite_*` tools to use.

`AGENTS.md` is local generated host state in this repository and is ignored by Git.

## V3 context-pack tools

All MCP-enabled agent hosts (Claude Code and Antigravity) can use the
context-pack MCP tools:

- `lmbrain_project_digest` — project overview (no parameters)
- `lmbrain_spec_context` — spec handoff context (requires `spec` parameter)
- `lmbrain_review_context` — review context (requires `spec` parameter)

These tools are read-only and registered through the same `lmbrain-lite-mcp` server. Spec and review context include applicable active `SKILL-*` procedures when the project defines them. Agents should use them for initial orientation before expanding to full artifacts.

`lmbrain-lite-mcp` also exposes skill lifecycle tools:

- `skill_activate`
- `skill_retire`

Skills are documented procedures, not executable MCP tools. The MCP server does not run skill commands automatically.

## Local Generated Files

These files are machine-specific and should not be committed:

- `.mcp.json`
- `.claude/`
- `AGENTS.md`
- root `.lmbrain-lite/` dogfooding state

The reusable distributed kit remains versioned at `kit/.lmbrain-lite/`.
