# LMBrain Lite

[![Latest release](https://img.shields.io/github/v/release/fathorMB/LMBrain-Lite?display_name=tag)](https://github.com/fathorMB/LMBrain-Lite/releases/latest)
[![Build installers](https://github.com/fathorMB/LMBrain-Lite/actions/workflows/build-installers.yml/badge.svg)](https://github.com/fathorMB/LMBrain-Lite/actions/workflows/build-installers.yml)

LMBrain Lite is a local-first desktop workspace for software projects run by **one lead agent**. Project state lives in readable Markdown under `.lmbrain-lite/`; the desktop app turns it into a pulse, a roadmap with progress, a wiki, and Project Memory for inspected external repositories.

The app starts no agent. You start **Claude Code** or **Codex** in your own terminal. The app registers the `lite_*` tools for both: in `.mcp.json` for Claude Code, and in `.codex/config.toml` for Codex. The lead can give the simpler tasks to a less powerful model of its own host.

Do you work on one project with two or more computers? Each computer runs its own lead. With **LAN peering** (Settings → Peering, off by default), the apps on the same project find each other, and each agent learns what the other agents do, what they plan, and when a task that it waits for is pushed. GitHub stays the source of truth.

It is the slim sibling of [LMBrain](https://github.com/fathorMB/LMBrain): no specs, reviews, debts, decisions, or agent profiles. Work management stops at the roadmap. Milestones hold tasks with checkboxes; an append-only log records what the agent did; the operator keeps one control: approving milestones.

[Download the latest release](https://github.com/fathorMB/LMBrain-Lite/releases/latest) · [Changelog](CHANGELOG.md) · [Blueprint](docs/blueprint.md)

## Install

Prebuilt packages are on the [Releases page](https://github.com/fathorMB/LMBrain-Lite/releases/latest). Builds target x64 Windows and x64 Linux.

- Windows: `LMBrainLite_<version>_x64-setup.exe` (installer) or `LMBrainLite_<version>_x64_en-US.msi`.
- Debian/Ubuntu: `LMBrainLite_<version>_amd64.deb`. Other x64 Linux: `LMBrainLite_<version>_amd64.AppImage`.

Installed builds bundle the `lmbrain-lite-mcp` sidecar and the kit. No account, no remote database.

## First run

1. Launch LMBrain Lite and choose a repository folder.
2. If it has no `.lmbrain-lite/`, select **Initialize LMBrain Lite kit**. If it is an LMBrain standard project (`.lmbrain/`), the app offers **Take over as a Lite project** instead: it shows what the standard kit holds and what Lite will not carry (reviews, debts, decisions, agent profiles, handoffs, MCP specs, the contract), initializes the Lite kit beside the untouched `.lmbrain/`, carries `knowledge/`, `skills/`, `design/` and `reports/`, and then Pulse offers the prompt with which the lead converts the roadmap, specs and status through the `lite_*` tools.
3. Open a terminal at the root of the repository, run `claude` or `codex`, and give it `.lmbrain-lite/templates/lead-bootstrap-prompt.md`.
4. Approve the first milestone on **Roadmap**. Watch **Pulse** while the agent works.

## Layout

| Path | What |
| --- | --- |
| `lmbrain-core/` | Rust core: milestones, tasks, log, note, digest, diagnostics, dreams, project memory, kit feedback, harness manifest |
| `lmbrain-mcp/` | `lmbrain-lite-mcp` sidecar exposing the `lite_*` tools over MCP stdio |
| `src-tauri/` | Tauri app backend: workspace, harnesses, git, design previews |
| `kit/.lmbrain-lite/` | The clean kit copied into a repository on initialization |
| `src/` | React frontend (Manrope + JetBrains Mono, `lt-*` primitives in `src/styles/global.css`) |
| `docs/blueprint.md` | Design decisions and contracts |

## Build

```bash
cargo test --workspace
cargo build --release -p lmbrain-lite-mcp
node scripts/prepare-sidecar.mjs
cargo build -p lmbrain
```

Frontend checks and a browser-only preview with sample data (no Tauri needed):

```bash
corepack pnpm lint && corepack pnpm test && corepack pnpm build
corepack pnpm dev   # then open http://localhost:5173/?mock
```

Run the desktop app:

```bash
corepack pnpm tauri dev
```

Regenerate TypeScript bindings after changing Rust models:

```bash
cargo test -p lmbrain --test export_types -- --ignored
```

## MCP tools

`lite_digest` (read first), `lite_roadmap`, `lite_log_read`, `lite_memory_list`, `lite_memory_get`, `lite_memory_remember`, `lite_memory_archive`, `lite_milestone_create`, `lite_milestone_status`, `lite_milestones_reorder`, `lite_task_add`, `lite_task_set`, `lite_task_renumber`, `lite_roadmap_regenerate`, `lite_log`, `lite_note_set`, `lite_claim`, `lite_release`, `lite_notice`, plus `dream_capture`, `lmbrain_feedback_*`, and `harness_*`. See `kit/.lmbrain-lite/mcp/README.md`.
