# Agent Hosts

LMBrain Lite supports external coding-agent hosts through local generated configuration and the `lmbrain-lite-mcp` server. Claude Code is the only host the app launches itself; Diorama is configured and probed but not yet launched (#20); Antigravity is registered but launched from its own IDE. The Codex and Pi hosts were removed in 0.2.0 (#19).

All agent starts remain user-controlled. LMBrain registers tools and instruction pointers; it does not autonomously launch agents.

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
`.mcp.json`. This matters for in-app Claude sessions because they inherit the
desktop app's process environment, which may not include the same `PATH` as an
interactive shell. If LMBrain cannot discover the binary automatically, set
`LMBRAIN_MCP_BIN` before starting the app.

Installer builds bundle `lmbrain-lite-mcp` as a Tauri sidecar, so new workspaces
should receive an absolute command path without requiring a separate PATH setup.
If automatic discovery would otherwise fall back to bare `lmbrain-lite-mcp`, LMBrain
preserves an existing absolute `.mcp.json` command while that file still exists.

The write is best-effort and idempotent.

## Diorama

Diorama is a headless harness for a local OpenAI-compatible engine. It reads the workspace `.mcp.json` in the same shape Claude Code does — `mcpServers.<key>.command` plus `args`, stdio only, from the workspace root and nowhere else — so it takes the same `lmbrain-lite` entry, and LMBrain Lite writes nothing extra for it.

**What this release does.** `diorama` is a host key in `.lmbrain-lite/HARNESSES.json`, it appears on the Harnesses tab with its probed version and the path it resolved, and enabling it in the manifest registers the sidecar in `.mcp.json`.

**Where the binary is.** Diorama is installed into a virtual environment and is frequently not on `PATH`, so the Harnesses card carries one machine-local setting, **Diorama path on this machine**. It is set once for the machine, not passed per session — the shape the removed `codex_bin` got wrong (#19). Resolution is: the configured path when it is set, `PATH` otherwise. A saved path must be absolute and must exist at the moment it is saved, so a typo is caught where it is made; a path that stops resolving later is reported by the probe as **missing, with the path it tried**, never as broken. Leaving the field empty clears it and `diorama` is looked for on `PATH` again. The card labels which route won — `Executable (configured)` or `Executable (on PATH)` — because a stale copy on `PATH` shadowing the venv is exactly the confusion this setting exists to end. The setting lives beside the other preferences in the app data directory and is never written into the kit.

**Starting a session.** **New session** offers Diorama beside Claude Code. It is native-only — the engine and the model are Diorama's own configuration, so there is no route or model to choose here — and it runs `diorama tui --workspace <cwd>` under a session id the app assigns (`--session-id`), or reopens one it assigned before (`--resume-id`). The workspace is passed explicitly, so a session started in a worktree (#18) is that tree while the sidecar's `--root` still points at the main tree.

**The preflight.** Before a tab exists, the app runs `diorama doctor --workspace <cwd>` and refuses the start with what doctor said. An unreachable engine, an unset model or a Python that is too old is the operator's to fix, and they must read it in the dialog rather than inside a session that already opened. Two refusals, both from doctor's own words:

- **A non-zero exit.** The refusal carries doctor's failing and not-checked lines and its closing verdict; the lines that passed are dropped as noise, and a pathological run is truncated rather than allowed to fill the dialog.
- **A zero exit whose `.mcp.json` doctor could not use.** Doctor reports that as a warning and still exits zero, but a Diorama session that cannot reach the sidecar has none of the `lite_*` tools: it would open, look healthy, and be unable to do the work. The start is refused with that line.

Doctor is given 120 seconds; its engine check can wait on a model that is still loading, but a preflight that never returns is a tab that never opens.

**Dispatch, and the rule that had to find a new carrier.** The dispatch card (#17) targets Diorama beside Claude Code and states, before it is confirmed, which host and which model the dispatch will actually use: a tier resolves to a Claude model on Claude Code, and stays informational on Diorama, where the engine is that machine's configuration.

The one-level dispatch rule — a sub-agent cannot ask for sub-agents — reaches the sidecar as `LMBRAIN_SUBAGENT` in its process environment. Claude Code inherits it from the session and passes it down; Diorama gives an MCP server only what the entry declares, merged over the SDK's safe default environment, so the variable would never arrive. It travels in the file instead:

> **A Diorama sub-agent runs in a worktree, and that worktree's `.mcp.json` declares `"env": { "LMBRAIN_SUBAGENT": "<SA-NN>" }` on the sidecar entry.**

The main tree's `.mcp.json` never carries it — that file is the lead's too, and a lead holding the flag could not dispatch at all — so a Diorama dispatch without a worktree is refused with that reason rather than opened unenforced. A rework whose original ran in the main tree is refused the same way, on the card, before it is confirmed. A later session in that worktree clears the flag rather than inheriting it, and nothing else is ever written into that `env`: it is a rule carrier, not a general environment.

Both halves are measured, not assumed: Diorama spawns the server with the declared variable present, and the sidecar refuses `lite_subagent_request` when it sees it.

Two rules hold from the start:

- **One `.mcp.json`, one owner.** Both hosts read the same file and take the same sidecar entry, so it is planned and written exactly once — by `claude-code` when it is enabled, because it alone manages the `lmbrain-browser` entry beside the sidecar; by `diorama` when it is the only host enabled. A browser entry Diorama did not write is left exactly where it was found.
- **The app never updates Diorama.** It is a wheel `pip` owns. The Harnesses row states that and shows the command, instead of offering a button that cannot work. Claude Code keeps its `claude update`.

The engine is Diorama's own configuration (`engine_base_url`, `model`, `api_key`, through its flag/environment/file precedence chain), not LMBrain's. That is why Diorama does not participate in the Ollama route, and why nothing in LMBrain Lite talks to the engine or to the console that manages it.

## tokensave (Code Index, 0.2.3)

tokensave is not a host. It is a second MCP server that the app registers for Claude Code and Diorama, in the same `.mcp.json`. The app uses the tokensave binary that is installed on the machine. It does not bundle, download, upgrade or configure tokensave globally, and it never runs `tokensave install`.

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

Diorama is probed and reported like any other host, but has no entry here: LMBrain Lite does not own the wheel and never runs `pip` on the operator's behalf (#20).

LMBrain passes fixed argv directly to the resolved executable, runs outside the workspace, never elevates privileges, and never guesses npm/Homebrew/native ownership. Only one update may run at a time, and sessions using the selected host must be closed first. A zero updater exit is not sufficient: LMBrain probes the executable again and reports the verified before/after version and path. Missing harnesses receive official installation guidance but are not installed automatically.

## Governed project harness environment

The optional `.lmbrain-lite/HARNESSES.json` is the source of project intent. Its strict schema permits enabled hosts (`claude-code`, `diorama`), portable required-tool identifiers, non-secret environment values, and supported LSP requirements. It rejects unknown fields, secret-like keys, commands, scripts, hooks, absolute paths, traversal, oversized input, and host-incompatible capabilities.

A manifest that still declares a host a previous release supported (`codex` or `pi`, dropped in 0.2.0; `open-code`, dropped earlier) does not fail as a generic unknown field. Validation reports one issue per removed host that names it, the `hosts.<key>` section to delete, and the version that dropped it. The app reports; the operator edits. Nothing is rewritten on their behalf.

The Environment page in the sidebar shows the effective configuration, deterministic native-file plan, approval state, and drift — strictly read-only. Since 4.0.2 (#87) the Project Lead manages the whole lifecycle through the MCP server: `harness_config_set` proposes the manifest, `harness_plan_preview` shows the exact native-file plan, `harness_manifest_approve` approves the previewed canonical digest for this machine/workspace identity, `harness_config_apply` materializes it, and `harness_approval_revoke` withdraws the approval. Apply uses a shared mutation lock, staged multi-file replacement, structural ownership, rollback, and machine-local applied-content hashes for drift detection (`harness_drift_status`). Approve and apply are digest-bound — a manifest that changed since the preview is refused — and every action is audited with its actor in `.lmbrain-lite/HARNESSES.audit.jsonl`.

## Governed browser capability

`HARNESSES.json` host configurations for Claude Code may declare a typed, allow-listed browser capability:

```json
{ "browser_mcp": { "provider": "playwright", "mode": "isolated", "headed": true } }
```

The schema accepts only the `playwright` provider and two modes, `isolated` (the default, phase 1) and `app-hosted` (#16); commands, arguments, URLs, environment variables, and browser-profile paths are rejected as unknown fields. Host adapters derive a fixed `.mcp.json` entry (`mcpServers.lmbrain-browser`) from the profile and never serialize agent-supplied strings:

- `isolated`: `node node_modules/@playwright/mcp/cli.js --isolated --browser chromium` (`--headless` appended when `headed` is `false`). The provider spawns its own throwaway Chromium in its own OS window; the app never sees it.
- `app-hosted`: `node node_modules/@playwright/mcp/cli.js --cdp-endpoint ${LMBRAIN_BROWSER_CDP} --browser chromium`. LMBrain Lite launches the same Playwright-provisioned Chromium itself, bound to loopback on an ephemeral port in a throwaway profile under the app's data directory, and hands the endpoint to the session as the `LMBRAIN_BROWSER_CDP` environment variable, which Claude Code expands when it spawns the server. The value is per run and per workspace and is never written into any file. `--cdp-endpoint` replaces `--isolated`: verified against `@playwright/mcp` 0.0.79, whose browser factory consults the CDP endpoint before the isolated flag, so the provider attaches instead of spawning. Headedness is the app's to decide when it launches, so `--headless` is not passed.

### The Browser page (app-hosted)

With an approved and applied `app-hosted` capability, the **Browser** page shows the agent's Chromium live: a `Page.startScreencast` feed painted on a canvas, the current URL and title, the navigation history of the session, and the browser's state (not started, starting, running, stopped, with the reason). The browser starts on demand with a native Claude session, or from the page; it is supervised and reaped by the app, dies with the workspace, and leaves no orphan process and no residual profile directory. Without the capability the page explains what to approve rather than showing a dead frame.

Read-only in this release: the operator watches and can stop the browser. No clicks, keys, credentials or take-over are forwarded; screencast frames are pixels, and nothing flows back. Operator take-over is a later issue. Nothing remote enters the app webview: the frame travels over the existing IPC as JPEG bytes, so `default-src 'self'` stands and no `frame-src` is widened.

The sidecar has no browser tools, and this is deliberate: it is stateless and file-only, with no channel to the running app, so browser state could not live there; and a Tauri webview is not drivable at agent grade (no CDP, no accessibility tree). Playwright stays the automation engine; the app owns the Chromium.

**Operator provisioning is a prerequisite; LMBrain never installs anything.** Before approving a manifest that declares the capability:

```bash
npm install --save-dev --save-exact @playwright/mcp
```

```bash
npx playwright install chromium
```

The plan preview reports discovery-only readiness (package presence and version under the project-local `node_modules`, and a best-effort Chromium runtime probe honoring `PLAYWRIGHT_BROWSERS_PATH`). A missing prerequisite marks the capability `failed` and the host not ready; absence is never reported as active. The same digest approval, atomic apply, preservation, rollback, and drift rules that govern the rest of the manifest apply to the browser entry, and dropping the capability from an approved manifest removes only the LMBrain-owned `lmbrain-browser` entry.

Diorama declares neither this capability nor an LSP policy: a manifest that puts `browser_mcp` under `diorama` is rejected with the phase-1 reason, and `lsp` with the host that does not support it — named, not silently ignored.

Privacy boundary: both modes run an isolated browser context. Neither attaches to the operator's personal browser or profile, and neither injects secrets. The `isolated` mode never exposes a remote-debugging endpoint; the `app-hosted` mode exposes one bound to loopback only, known to the app and the session environment and to no file. Chrome DevTools MCP and attachment to the operator's own browser remain out of scope. Hosts other than Claude Code reject the capability.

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
- `.diorama/` — Diorama keeps its resumable sessions under `<workspace>/.diorama/sessions`, so a workspace that has run one has this directory. It is local state, like `.claude/`.
- `AGENTS.md`
- root `.lmbrain-lite/` dogfooding state

The reusable distributed kit remains versioned at `kit/.lmbrain-lite/`.
