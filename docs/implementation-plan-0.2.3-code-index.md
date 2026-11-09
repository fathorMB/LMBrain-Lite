# LMBrain Lite 0.2.3 — Code Index (tokensave) and Language Directives implementation brief

## Mission

Implement and deliver LMBrain Lite `0.2.3` on this machine. The release has
two parts:

1. **Code Index** — tokensave becomes a native part of every workspace
   (everything from *Settled product decisions* to *Kit migration*).
2. **Language Directives** — a mandatory language contract for the agents:
   they talk to the operator in Italian or English, and everything they write
   into the brain, the code and its comments is in ASD-STE100 Simplified
   Technical English (section *Language directives*).

For the first part, the release makes
**tokensave** a native part of every LMBrain Lite workspace: the app finds the
tokensave binary already installed on the machine, builds and keeps a code
index for the project, extends that index to the brain's own documents under
`.lmbrain-lite/`, and registers the tokensave MCP server so the lead (and
every sub-agent) navigates code through the graph instead of reading files.

When the binary is not installed, the app does not install it: it guides the
operator through the setup and picks it up as soon as it resolves.

This file is the implementation brief for the implementing agent. Treat the
product decisions below as settled. Inspect the current implementation before
changing it, preserve unrelated work, and use the existing architectural
patterns (the Diorama machine-local path, the `.mcp.json` builder, the
browser entry ownership, diagnostics) rather than introducing a second
mechanism.

The operator will have the resulting pull request reviewed separately. Do not
merge the pull request yourself.

## Required Git and delivery workflow

Work in the existing checkout:

```text
E:\Git\LMBrain-Lite
```

1. Confirm that the checkout is on `main` and inspect `git status`. If
   unrelated changes are present, preserve them and report the conflict
   instead of discarding, resetting, or overwriting them.
2. Fetch `origin` and fast-forward local `main` only. Do not use a destructive
   reset.
3. Create and switch to the dedicated branch `codex/release-0.2.3`. If it
   already exists, inspect it before proceeding; never delete or reset an
   existing branch to make the name available.
4. Implement the complete scope below on that branch, in coherent commits
   (core, app, kit/release changes independently reviewable).
5. Run the complete verification gate in this document.
6. Push with upstream tracking (`git push -u origin codex/release-0.2.3`).
   Never force-push.
7. Open a pull request against `main` with the GitHub CLI, titled
   `feat: code index and language directives for v0.2.3`. The body must contain
   a product summary, the ownership contract for `.mcp.json` and
   `.tokensave/config.json`, the setup-guidance flow, the language contract
   and what of it is enforced versus only instructed, the verification
   commands with their results, and an honest list of what was not verified
   manually.

## Settled product decisions

| Decision | Settled as |
| --- | --- |
| Default | **On** for every workspace, existing and new. The operator can turn it off per workspace or globally. |
| Binary | The tokensave **already installed on the machine**. Never bundled, never downloaded, never upgraded by the app. |
| Binary missing | The app **guides the setup** (install commands per platform, a path field, "Check again") and resolves the binary again without a restart. |
| Brain docs | Indexed: `knowledge/`, `milestones/`, `memory/`, `skills/`, `design/`, `PROJECT.md`. Excluded: generated, append-only, transient and machine-local files. |
| Worktrees | A session in a worktree uses the **main tree's index**, and its brief says so explicitly. Per-worktree indexing is out of scope. |
| `tokensave install` | **Never run.** The app writes its own `.mcp.json` entry; it never touches `~/.claude.json`, `~/.claude/settings.json`, hooks, or rules files. |
| Telemetry | The app turns update checks off for processes it spawns. It never changes the machine-global `upload_enabled`; it discloses it and offers the command. |

## Facts about tokensave the design relies on

Read from the tokensave 7.16.0 source; re-verify any you depend on at
implementation time, since tokensave versions do not follow SemVer.

- Markdown has a real extractor (`md`, `markdown`): every heading is a
  `Module` node, links to local source files become `Uses` edges, frontmatter
  is skipped. Ranked search sees headings only; paragraph text is reachable
  through `tokensave_search` with `literal: true`, which scans every file
  that has a row in the index.
- Dot-prefixed directories are pruned during indexing unless an `include` or
  `force_include` glob admits them. `force_include` also overrides
  `.gitignore`; an `exclude` glob still wins over both. These live in
  `.tokensave/config.json`.
- `tokensave init` builds the index. Without a TTY it writes `.tokensave/` to
  `.git/info/exclude` itself and skips its git-hook offer. `sync` is
  incremental and refuses an uninitialized project.
- There is no file watcher. `serve` runs a catch-up sync when it starts and a
  staleness check on every tool call (30 s cooldown, up to 2000 files), so an
  initialized index stays fresh while agents use it.
- `serve` never creates an index. With `--path <root>` it serves that project
  only; without `--path` it may fall back to the single project registered in
  the global DB, which is why `--path` is mandatory here.
- A running server holds its SQLite DB open: on Windows `.tokensave/` cannot be
  deleted while it runs.
- `TOKENSAVE_UPDATE_CHECK=off` silences the GitHub version check. The daily
  savings counter upload is governed by `upload_enabled` in the machine-global
  `~/.tokensave/config.toml` (`tokensave disable-upload-counter`).
- Embedding tokensave as a library is not viable: its parse workers re-spawn
  `current_exe()`, which inside Tauri is the app. Always drive the CLI binary
  as a separate process.

## Product boundary

In scope:

- binary discovery, version check and guided setup;
- index lifecycle per workspace (init, sync, status, rebuild);
- the brain-document scope in `.tokensave/config.json`;
- the `tokensave` entry in every `.mcp.json` the app writes;
- status in the app (Environment card, Pulse chip, Settings), diagnostics;
- the lead contract, sub-agent brief and operator documentation;
- kit migration 0.2.2 → 0.2.3, versions and changelogs.

Out of scope (state them in the PR as follow-ups, do not build them):

- per-worktree indexes and tokensave multi-branch (`branch add`);
- an Antigravity entry (its config is user-global and single-workspace);
- Claude Code permission allow-lists for tokensave tools;
- any app-side use of the index (search page, graph overlay);
- installing, upgrading or configuring tokensave globally.

## Binary discovery

Add a machine-local setting **tokensave path on this machine** next to
`diorama_bin` in `HarnessSettings` (`src-tauri/src/commands/harnesses.rs`),
with the same contract: absolute, must exist when saved, empty clears it, a
path that stops resolving later is reported as **missing, with the path it
tried**, never as broken.

Resolution order:

1. the configured path;
2. `PATH` of the app process;
3. well-known install locations, because the desktop app's `PATH` often lacks
   them: `~/.cargo/bin/tokensave[.exe]`, the Scoop shim
   (`~/scoop/shims/tokensave.exe`), and on macOS `/opt/homebrew/bin` and
   `/usr/local/bin`.

The probe runs `tokensave --version` (5 s timeout, no stdin) and reports
`resolved_path`, which route won (`configured`, `PATH`, `well-known`) and the
version. Define `MIN_TOKENSAVE_VERSION = 7.16.0` (the version this brief was
verified against). Below it the state is **outdated**: the index still works
if it already exists, but the setup guide shows the upgrade command.

Write the **absolute resolved path** into `.mcp.json`, never the bare name, for
the same reason the sidecar does (sessions inherit the app's environment).

## Guided setup

When the binary does not resolve, or is outdated, the Code Index card shows a
setup guide instead of a status. It never executes an installer.

- One short paragraph: what tokensave gives the agents and that it runs
  locally.
- Install commands per platform, each copyable, with the current platform
  first:
  - Windows: `scoop bucket add tokensave https://github.com/aovestdipaperino/scoop-bucket` then `scoop install tokensave`;
  - macOS: `brew install aovestdipaperino/tap/tokensave`;
  - any platform with Rust: `cargo install tokensave`;
  - prebuilt binaries: a link to the project's latest GitHub release.
- For outdated: `tokensave upgrade` (or the package manager's upgrade).
- The **tokensave path on this machine** field, for installs outside the
  known locations.
- **Check again**: re-probes and, on success, starts the index for the open
  workspace immediately, without leaving it.
- A disclosure line: tokensave uploads an anonymous daily savings counter by
  default; the copyable `tokensave disable-upload-counter` turns it off for
  the machine. The app does not run it.
- A warning, in plain words, not to run `tokensave install` for this project:
  LMBrain Lite already registers the server, and `install` also writes global
  hooks and rules.

The guide is reachable from the Environment card, the Pulse chip and the
diagnostic. Dismissing it is per workspace and machine-local; it reappears
only if the state changes.

## Enablement

- Global setting (Settings → General): **Code index (tokensave)**, default
  on.
- Per-workspace override, machine-local, keyed by canonical workspace root, in
  the app data directory (never in the kit, never in the repository). Values:
  inherit (default), off.
- Off means: no index jobs run, the LMBrain-owned `tokensave` entry is removed
  from `.mcp.json`, and an existing `.tokensave/` is left exactly as it is.
  The app never deletes `.tokensave/`.

## Index lifecycle

A `CodeIndexService` in the app state owns one background job per workspace.
States, exposed as one typed status:

`disabled` · `binary-missing` · `binary-outdated` · `not-indexed` ·
`indexing` · `syncing` · `ready` · `failed`

- **On workspace open** (inside `open_workspace`, after `set_root`, never
  blocking the open):
  - binary missing → `binary-missing`, nothing else;
  - no `.tokensave/tokensave.db` → run `init`;
  - otherwise → run `sync`.
- **Init sequence** — order is mandatory because whether `init` preserves a
  pre-existing `config.json` is not guaranteed:
  1. `tokensave init` in the workspace root;
  2. merge the LMBrain scope into `.tokensave/config.json` (below);
  3. `tokensave sync` so the brain documents enter the index.
- Every spawned process: working directory = workspace root, stdin null (no
  TTY: no prompts, no git hooks), `TOKENSAVE_UPDATE_CHECK=off`, stdout and
  stderr captured; the last 40 lines of stderr are kept for `failed`.
- Timeouts: `init` 30 min, `sync` 10 min. A timeout is `failed` with the
  reason.
- One job per workspace; a second request while one runs is coalesced.
- **Leaving the workspace** kills the job. On the next open, if
  `tokensave verify` fails the state is `failed` with **Rebuild index**
  offered; the app never deletes `.tokensave/` on its own.
- **Rebuild index** (operator action): stops the job and runs the init
  sequence again. If `init` refuses an existing index, use its documented
  force option; if none exists, report it as a blocker in the PR rather than
  deleting files.
- After `ready` the app does not sync on file events: `serve`'s own staleness
  check keeps the index fresh while agents use it. Sync runs again on the next
  workspace open, and on **Sync now** in the card.
- Emit `code-index-status` events on every transition; the card and Pulse
  chip subscribe.

## Brain-document scope (`.tokensave/config.json`)

LMBrain Lite manages exactly two keys, **append-only and merge-preserving**:
every other key, and every value the operator added to these two, is kept
byte-for-byte in meaning. The merge is idempotent and writes only when the
result differs, through a temp file and rename.

`force_include` (also covers projects where `.lmbrain-lite/` is gitignored):

```text
.lmbrain-lite/PROJECT.md
.lmbrain-lite/knowledge/**
.lmbrain-lite/milestones/**
.lmbrain-lite/memory/**
.lmbrain-lite/skills/**
.lmbrain-lite/design/**
```

`exclude` (wins over `force_include`; keeps noise out of `literal` results):

```text
.lmbrain-lite/LOG.md
.lmbrain-lite/ROADMAP.md
.lmbrain-lite/NOTE.md
.lmbrain-lite/sessions/**
.lmbrain-lite/subagents/**
.lmbrain-lite/approvals/**
.lmbrain-lite/dreams/**
.lmbrain-lite/reports/**
.lmbrain-lite/templates/**
.lmbrain-lite/**/*.audit.jsonl
.lmbrain-lite/*-stage-*/**
.lmbrain-lite/*-backup-*/**
```

Keep both lists as one constant in `lmbrain-core` (a new
`code_index` module), so tests, the merge and the docs share one source.
`AGENT.md`, `OPERATOR.md` and the kit READMEs stay out of the index: the
agent reads the contract directly and would otherwise get it back as search
noise.

If `config.json` is unparseable, do not overwrite it: the state is `failed`
with that reason.

## `.mcp.json` entry

Extend `build_claude_mcp_config` in `lmbrain-core/src/harness_environment.rs`
with a `CodeIndexEntry` parameter, shaped like `BrowserEntry`:

- `Untouched` — leave whatever is there;
- `Managed(Some(def))` — write the LMBrain entry;
- `Managed(None)` — remove the entry **only if LMBrain owns it**.

The entry, under key `tokensave` (the same key a user's own tokensave install
uses, so Claude Code resolves to one server and the project entry wins over a
user-scope one):

```json
"tokensave": {
  "command": "<absolute tokensave path>",
  "args": ["serve", "--path", "<absolute main-tree root>"],
  "env": { "TOKENSAVE_UPDATE_CHECK": "off" }
}
```

Ownership: LMBrain owns the `tokensave` entry when it is absent, or when it is
equal to the last definition LMBrain wrote for that directory (record it, by
canonical directory, in the machine-local store). An entry the operator wrote
by hand, or one from `tokensave install --local`, is **foreign**: never
rewritten, never removed, and reported in the card as *registered outside
LMBrain Lite*.

When it is written:

- only while the state is `ready`, `syncing` or `binary-outdated` with an
  existing index — a server pointed at a missing index starts in "no default
  project" mode and would mislead the agent;
- by every path that writes `.mcp.json`: workspace auto-registration, the
  take-over flow, the worktree and sub-agent registrations
  (`register_mcp_server_in`, `register_subagent_mcp_server_in`), and the
  harness planner/materializer, which must pass the same managed entry, so
  applying an approved manifest never drops it;
- a transition into `ready` refreshes the main tree's `.mcp.json` (running
  sessions pick it up on their next start).

Diorama reads the same file and gets the entry for free; verify with
`diorama doctor` that it accepts the extra server, and record the result.

## Worktrees

A session in a worktree gets the same entry with `--path` pinned to the **main
tree root**, mirroring the sidecar's `--root`. No index is built in a
worktree.

Consequence, stated to the agent rather than hidden: tokensave answers from
the main tree, so files changed in the worktree are not reflected. Add to
`templates/subagent-brief.md` and to the seeded dispatch brief, only when the
dispatch targets a worktree and the entry is present:

> Code navigation: the tokensave tools answer from the main tree's index, not
> this worktree. For files you have changed here, read them directly.

## Diagnostics

Add to `lmbrain-core/src/diagnostics.rs`, computed from files only (the core
does not probe binaries):

- `code-index-missing` (info): `.lmbrain-lite/` exists, no
  `.tokensave/tokensave.db`. The app suppresses it in Pulse when the workspace
  is disabled, and replaces it with its own richer status; in `lite_digest`
  it tells the agent the tokensave tools may be absent.

The app adds to its Pulse diagnostics, not to the core: `binary-missing`,
`binary-outdated`, `failed`, each linking the Code Index card.

## Lead contract and operator documentation

`kit/.lmbrain-lite/AGENT.md`, new section **Code navigation** after
**Working**:

- When the `tokensave` tools are present, use `tokensave_context` before
  reading source files, `tokensave_search` for a symbol, and
  `tokensave_search` with `literal: true` for text — including the brain
  documents (`knowledge/`, `milestones/`, `memory/`, `skills/`, `design/`).
- The index is the app's: do not run `tokensave init`, `install`,
  `uninstall` or `wipe`, and do not edit `.tokensave/`.
- In a worktree, the index is the main tree's (see above).
- When the digest reports `code-index-missing`, work normally with file reads;
  do not try to fix it.

Also update: `kit/.lmbrain-lite/OPERATOR.md` (what Code Index is, how to turn
it off, the setup guide), `kit/.lmbrain-lite/mcp/README.md` (the second
server), `kit/.lmbrain-lite/UPGRADING.md`, `docs/blueprint.md` (kit layout
note, app pages, Tauri commands), `docs/agent-hosts.md` (the entry and its
ownership), `README.md` if it lists prerequisites.

## Tauri commands and types

- `code_index_status` → the typed status (state, binary probe, index facts
  from `branch-meta.json`, last sync time, entry ownership, last error).
- `code_index_sync`, `code_index_rebuild`.
- `code_index_set_enabled { scope: global | workspace, enabled }`.
- `set_tokensave_path` (validated like the Diorama path), `probe_tokensave`.
- Event `code-index-status`.

Add the models under `src-tauri/src/models/`, export them through
`src-tauri/tests/export_types.rs`, regenerate `src/types/generated.ts`, and
extend `src/dev/mockIpc.ts` with every state so the browser mock can show
them.

## App UI

- **Environment** page: a **Code Index** card — state, binary path and route,
  version, last sync, entry ownership, actions (Sync now, Rebuild index, Turn
  off for this workspace), or the setup guide.
- **Pulse**: a small chip (`Code index: ready` / `indexing…` / `setup needed`
  / `failed`) linking the card. No chip when disabled.
- **Settings → General**: the global toggle and the tokensave path field.
- Follow the existing `lt-*` primitives and the visual direction; no new
  design system pieces.

## Kit migration from 0.2.2 to 0.2.3

No new paths under `.lmbrain-lite/`, no protected-state changes. The kit-owned
files that change (`AGENT.md`, `OPERATOR.md`, `README.md`, `mcp/README.md`,
`UPGRADING.md`, the directory READMEs) follow the existing kit-owned
classification;
add a migration test proving a 0.2.2 project upgrades with its memory records,
milestones and log unchanged. `.tokensave/` is outside the kit and never
appears in a migration plan. Update `src/lib/migrationPrompt.ts` if it lists
changed files.

Note (corrected during implementation): `templates/` **is** kit-owned. The
migration enumerates the bundled templates (`kit_owned_paths` in
`lmbrain-core/src/kit_migration.rs`), so a changed template reaches existing
projects through the next migration. Existing projects that have not
migrated yet still receive the rules through text the app or the sidecar
generates (the digest, the tool descriptions, the seeded brief, the
`AGENTS.md` block).

The language directives add one kit-owned file, `WRITING.md` (see below):
add it to `KIT_OWNED_FILES`, to the list in `UPGRADING.md` and to the
migration prompt, and test that a 0.2.2 project receives it.

## Language directives

### Contract (settled)

| Audience | Language |
| --- | --- |
| Conversation with the operator (chat, questions, reports in the session) | **Italian or English.** The agent answers in the language of the operator's last message when it is Italian or English; for any other language, English. |
| Everything written into the brain (`.lmbrain-lite/**`: milestones, tasks, log lines, the note, knowledge pages, memory records, skills, design notes, dreams, sub-agent requests and briefs, kit feedback) | **ASD-STE100 Simplified Technical English. Mandatory.** |
| Source code: identifiers, comments, doc comments, string literals that are documentation (error and log messages written by the agent) | **ASD-STE100.** Identifiers in English, from STE-approved words where a technical name is not needed. |
| Project documentation in the repository (`README`, `docs/`, changelogs) | **ASD-STE100.** |
| Commit messages and pull-request descriptions | **ASD-STE100** (they document the code). |

Not covered: text the operator writes; quoted material (error output, third
party text, user-facing product copy that a specification gives in another
language); existing text the agent does not touch. When the agent edits a
section, it brings that section into compliance; it does not rewrite the
brain or the codebase in bulk without a task for it.

### Where the contract lives

1. **`kit/.lmbrain-lite/WRITING.md`** — new, kit-owned. The writing rules in
   short, numbered form, written by us in our own words (do not copy the
   ASD-STE100 specification or its dictionary; they are copyrighted — link
   the official ASD-STE100 page and say the operator can request the current
   issue there). Cover at least:
   - use approved words with their one approved meaning; technical names and
     technical verbs of the project are allowed;
   - procedural sentences: max 20 words; descriptive sentences: max 25 words;
   - one instruction per sentence; instructions in the imperative;
   - max 6 sentences per descriptive paragraph; use vertical lists;
   - active voice; simple tenses only (present, simple past, future);
   - no `-ing` forms except in technical names; no phrasal verbs;
   - keep articles and short connecting words; no noun clusters of more than
     three words;
   - warnings and cautions start with a simple command;
   - plus short before/after examples taken from typical brain content (a task
     line, a log line, a code comment).
2. **`AGENT.md`** — rule 0 at the top of **Always**, before `lite_digest`:
   the table above in three sentences, a pointer to `WRITING.md`, and the
   statement that the rule is mandatory and applies to sub-agents too.
3. **`lite_digest`** — a fixed `writing_rules` field (two sentences, the
   contract plus the pointer to `WRITING.md`). The digest is the first read of
   every session on every host, so the rule reaches agents that skip
   `AGENT.md`.
4. **MCP tool descriptions** — every free-text parameter of a writing tool
   (`lite_milestone_create`, `lite_task_add`, `lite_task_set` reason,
   `lite_log`, `lite_note_set`, `lite_memory_remember`, `lite_memory_archive`
   reason, `lite_subagent_request`, `dream_capture`,
   `lmbrain_feedback_record`) says: *Write in ASD-STE100 Simplified Technical
   English.* Tool descriptions are part of the protocol, so they need no
   migration.
5. **Sub-agent dispatch** — the brief the app seeds (`session_write`) starts
   with the same two sentences, so a sub-agent in any host gets them before
   the project migrates its kit. Update `templates/subagent-brief.md` and
   `templates/lead-bootstrap-prompt.md` too.
6. **Kit-owned documents** — rewrite `AGENT.md`, `OPERATOR.md`, `README.md`,
   `UPGRADING.md`, `mcp/README.md` and the directory READMEs to comply. They
   are brain documentation, and they are the examples the agent imitates. All
   new text in this release (including the *Code navigation* section) is
   written to `WRITING.md` from the start.

### Soft enforcement in the sidecar

A full STE check needs the dictionary and is not possible here. Add a small,
deterministic checker in `lmbrain-core` (new module `writing`) that catches the
mechanical rules only:

- sentence longer than 25 words (20 for task lines and imperative sentences);
- paragraph longer than 6 sentences;
- a passive-voice pattern (`is|are|was|were|be|been|being` + past participle)
  as a hint, not a rule;
- text that is obviously not English (high share of Italian stop-words), since
  the most likely violation is the agent writing the brain in the operator's
  language.

Behavior:

- every writing tool runs it on its free-text arguments and returns
  `writing_warnings` (rule, offending excerpt, short hint) in its result;
- **the write is never refused** — a heuristic must not block real work;
- the non-English check is the exception that matters: return it first and
  phrase it as a contract violation the agent must correct with a follow-up
  write;
- Code comments and repository docs are not checked by the sidecar; they are
  covered by the contract only.

Keep thresholds and the stop-word list as constants in the module, with unit
tests on Italian, compliant STE and long-sentence samples.

### Operator-facing text in the app

The app's own UI copy is out of scope. The operator reads STE English in
Pulse (log lines, the note, tasks): that is intended.

## Version and changelog work

Set `0.2.3` in `package.json`, `src-tauri/Cargo.toml`,
`lmbrain-core/Cargo.toml`, `lmbrain-mcp/Cargo.toml` and
`kit/.lmbrain-lite/VERSION`; run the documented offline Cargo update so
`Cargo.lock` follows. Add entries to `CHANGELOG.md` and
`kit/.lmbrain-lite/CHANGELOG.md`. Link this brief from `docs/README.md`.

## Required tests

### Core

- `build_claude_mcp_config`: writes, keeps, and removes the `tokensave`
  entry per `CodeIndexEntry`; never touches a foreign entry; preserves the
  sidecar, the browser entry and unrelated servers; subagent `env` unaffected.
- `code_index` scope merge: into an absent, empty, minimal and operator-edited
  `config.json`; idempotent (second run writes nothing); operator values kept;
  unparseable file refused untouched; `exclude` lines present.
- Diagnostic `code-index-missing` appears and disappears with the DB file.
- Migration 0.2.2 → 0.2.3 keeps protected bytes and adds `WRITING.md`.
- `writing` checker: long sentence (descriptive and procedural limits), long
  paragraph, passive hint, Italian text flagged first, compliant STE sample
  returns no warnings, code spans and paths are not counted as words.
- `build_digest` carries the fixed `writing_rules` field.

### MCP

- Every writing tool returns `writing_warnings` for a non-compliant argument
  and still performs the write.
- Every free-text parameter description of a writing tool carries the STE
  sentence (one test over the registry, so a new tool cannot skip it).

### App (Rust)

- Binary resolution: configured wins; stale configured reported with path;
  PATH; well-known fallback; version parsing and the outdated threshold.
- Lifecycle state machine with a fake runner: open → init → merge → sync →
  ready; existing DB → sync; failure keeps stderr tail; timeout; coalescing;
  kill on leave; disabled runs nothing and removes only an owned entry.
- Every `.mcp.json` writer carries the entry when ready, including worktree
  registration with `--path` pinned to the main tree and the harness apply.
- Ownership record: owned vs foreign detection.

### Frontend

- Code Index card in every state, the setup guide's platform ordering and
  copy buttons, Check again → indexing, Pulse chip states, Settings toggle and
  path validation errors.

### End-to-end on this machine (manual, recorded in the PR)

Using the installed tokensave: open a fresh test repository with a
`.lmbrain-lite/` kit → index builds → `tokensave tool search` (or an MCP call)
finds a heading from `knowledge/` and literal text from a milestone, and does
not return `LOG.md` lines. Start a Claude Code session in the app and confirm
the `tokensave` tools are listed and answer for that project.

## Acceptance scenarios

1. Fresh machine without tokensave: opening a workspace never blocks; Pulse
   shows *setup needed*; the guide shows the Windows commands first; after
   installing and **Check again**, the index builds without reopening.
2. Installed tokensave, new workspace: index builds in the background,
   `.git/info/exclude` gains `.tokensave/`, no git hooks are installed,
   `.mcp.json` gains the owned `tokensave` entry once `ready`.
3. A milestone title and a knowledge page body are found through the tools;
   `ROADMAP.md` and `LOG.md` are not.
4. The operator's own `tokensave` entry in `.mcp.json` survives every open,
   apply and toggle untouched, and the card says it is foreign.
5. Turning the workspace off removes the owned entry and leaves `.tokensave/`
   intact; turning it on again syncs instead of re-initializing.
6. A sub-agent dispatched into a worktree gets the entry pinned to the main
   tree and the worktree line in its brief.
7. Applying an approved harness manifest keeps the entry.
8. No file under `~/.claude*`, `~/.tokensave/config.toml` or the repository's
   `.git/hooks` is modified by the app at any point.
9. A lead session asked in Italian answers in Italian, and the milestone,
   tasks and log lines it writes are in STE English.
10. `lite_log` with an Italian sentence writes the line and returns a
    non-English warning; the agent's follow-up corrects it.
11. A sub-agent dispatched on either host receives the language rule in its
    seeded brief.
12. A 0.2.2 project upgraded to 0.2.3 has `WRITING.md`, the new `AGENT.md`
    rule 0, and unchanged project state.

## Verification gate

From the repository root, fix failures attributable to the branch:

```text
node scripts/check-version.mjs
corepack pnpm lint
corepack pnpm test
corepack pnpm build
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release -p lmbrain-lite-mcp
cargo test -p lmbrain --test export_types -- --ignored
```

Then rerun the generated-type synchronization test. Exercise the browser mock
at `http://localhost:5173/?mock` in every Code Index state and inspect the
card at the minimum window size. Record manual verification in the PR body;
do not claim what was not performed.

## Implementation order

1. Core: `code_index` module (scope constants, config merge), `CodeIndexEntry`
   in the `.mcp.json` builder, diagnostic, tests.
2. App: binary discovery and settings, probe, tests.
3. App: `CodeIndexService` lifecycle, ownership record, wiring into every
   `.mcp.json` writer and `open_workspace`, tests.
4. Tauri commands, models, generated types, mock IPC.
5. UI: Environment card with setup guide, Pulse chip, Settings.
6. Language directives: `writing` checker in core, `writing_rules` in the
   digest, `writing_warnings` and parameter descriptions in the sidecar, the
   dispatch seed, tests.
7. Contracts and docs: `WRITING.md`, `AGENT.md` rule 0 and *Code navigation*,
   the STE rewrite of the kit-owned documents, templates, blueprint,
   agent-hosts.
8. Migration (`WRITING.md` kit-owned), versions, changelogs, full gate,
   manual end-to-end, PR.

Do not reduce the scope silently when an edge case is difficult. Implement
the safe behavior described here or document a genuine blocker for the
operator.
