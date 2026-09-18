# LMBrain Lite 0.2.2 — Project Memory implementation brief

## Mission

Implement and deliver LMBrain Lite `0.2.2` on this machine. The release adds a
read-only **Project Memory** page and a project-local brain area in which the
lead remembers useful facts about other locally cloned Git repositories it
encounters while working.

This file is the implementation brief for the Terra agent. Treat the product
decisions below as settled. Inspect the current implementation before changing
it, preserve unrelated work, and use the existing architectural patterns rather
than introducing a second state system.

The operator will have the resulting pull request reviewed separately. Do not
merge the pull request yourself.

## Required Git and delivery workflow

Work in the existing checkout:

```text
E:\Git\LMBrain-Lite
```

1. Confirm that the checkout is on `main` and inspect `git status`. The checkout
   was clean when this brief was created. If unrelated changes are now present,
   preserve them and report the conflict instead of discarding, resetting, or
   overwriting them.
2. Fetch `origin` and fast-forward local `main` only. Do not use a destructive
   reset.
3. Create and switch to the dedicated branch:

   ```text
   codex/release-0.2.2
   ```

   If that branch already exists, inspect it before proceeding. Reuse it only
   when it is clearly the branch for this implementation; never delete or reset
   an existing branch to make the name available.
4. Implement the complete scope below on that branch. Make coherent commits
   with descriptive messages. More than one commit is encouraged when it keeps
   the core/MCP, app, and release/kit changes independently reviewable.
5. Run the complete verification gate in this document.
6. Push the branch with upstream tracking:

   ```text
   git push -u origin codex/release-0.2.2
   ```

   Never force-push.
7. Create a pull request against `main` using the GitHub CLI. Use this title:

   ```text
   feat: add project memory for v0.2.2
   ```

   The pull request body must contain:

   - a concise product summary;
   - the storage and deduplication contract;
   - the new MCP commands;
   - the kit migration behavior;
   - every verification command run and its result;
   - any limitation or follow-up that remains.

8. Leave the pull request open and unmerged for review. In the final report,
   provide the branch name, commit hashes, pull request URL, test results, and
   any review-sensitive design choice.

If authentication or permission prevents push or pull-request creation, finish
and verify the local branch, then report the exact blocker and the command that
failed. Do not weaken repository security or rewrite remotes to work around it.

## Product boundary

The memory belongs to the current LMBrain Lite workspace and is committed with
that repository. It describes **other projects/repositories**, not people or
project leads.

The external repositories:

- are locally cloned Git repositories;
- may live outside the current workspace;
- may never have been opened with LMBrain Lite or LMBrain;
- need no `.lmbrain-lite/` or `.lmbrain/` directory;
- are read-only from the perspective of every new memory command.

The current project's `.lmbrain-lite/` remains the only write boundary.

Project Memory is different from the existing knowledge base:

- `knowledge/` describes durable facts about the current project;
- `memory/projects/` describes external repositories and why knowledge about
  them is useful to the current project;
- memories may become stale, so every observation carries repository-state
  provenance and a `last_seen` timestamp.

## Autonomy model

Autonomy is contract-driven, not background surveillance.

The lead may call the memory mutation command without a separate operator
prompt when an already-authorized task genuinely takes it into an external
repository and it finds a durable, relevant, evidence-backed fact. An explicit
operator request such as "remember this repository" must also work.

The lead must not:

- scan drives or project folders looking for repositories to catalogue;
- open unrelated repositories merely to populate memory;
- record a repository that was only mentioned but not inspected;
- record guesses, temporary observations, secrets, credentials, personal data,
  or large copied code excerpts;
- turn a memory into a milestone or task automatically;
- write anything to the external repository.

An autonomous memory requires:

- concrete relevance to the current project;
- one material observation;
- at least one evidence path inside the external repository;
- the current task or milestone context when one exists.

This memory write is supporting project state, like a log entry. It does not
need its own milestone or operator approval. It must nevertheless be visible in
`LOG.md`.

## Brain layout

Add this area to the bundled kit:

```text
.lmbrain-lite/
  memory/
    README.md
    projects/
      MEM-001-diorama.md
      MEM-002-lmbrain.md
```

Rules:

- `memory/README.md` is kit-owned.
- Every other path below `memory/` is project-owned.
- `memory/projects/` may be absent until the first memory is created.
- Memory files are readable Markdown with YAML frontmatter.
- Stable identifiers use `MEM-NNN`, starting at `MEM-001`.
- Filenames use `MEM-NNN-<name-slug>.md`; identity comes from frontmatter, not
  the filename.
- Physical deletion is not part of 0.2.2. Obsolete records are archived.

## Memory schema

Implement typed Rust models and generate their TypeScript declarations through
the existing `ts-rs` flow. The exact formatting may follow established helpers,
but the persisted contract must carry the following information.

```yaml
---
id: MEM-001
schema_version: 1
name: Diorama
status: active
relationship: integration
repository_path: "E:/Git/Diorama"
remote_url: "https://github.com/example/Diorama"
created: "2026-09-18T10:00:00+02:00"
updated: "2026-09-18T12:30:00+02:00"
last_seen: "2026-09-18T12:30:00+02:00"
encounter_count: 2
tags: [agent-host, local-engine]
encounters:
  - timestamp: "2026-09-18T10:00:00+02:00"
    trigger: autonomous
    actor: lead
    context: M-03/T-02
    commit: abc123
    branch: main
    dirty: false
    observation: "Diorama reads the workspace .mcp.json directly."
    evidence:
      - path: README.md
        note: "Documents MCP discovery."
---
# Diorama

## Summary

Local coding-agent host backed by an OpenAI-compatible engine.

## Relevance

LMBrain Lite launches Diorama sessions and must generate configuration it can consume.
```

Required domain types:

- `ProjectMemory`
- `ProjectMemorySummary`
- `MemoryEncounter`
- `MemoryEvidence`
- `MemoryRelationship`
- `MemoryStatus`
- `MemoryTrigger`
- `MemoryRememberInput`
- `MemoryError`
- a bounded memory digest type for `lite_digest`

Closed values:

```text
MemoryStatus: active | archived

MemoryTrigger: explicit | autonomous

MemoryRelationship:
  dependency | consumer | integration | upstream | sibling | tooling |
  reference | other
```

The parsed app model must also expose:

- the workspace-relative memory file path;
- whether the stored local repository path is currently available;
- whether the memory file is malformed;
- parsed encounter data for the detail view.

A missing local repository path is not malformed and must not degrade workspace
health. Paths are machine-specific hints; the remote is the portable identity
when available.

## External repository resolution and safety

The existing `PathGuard` protects paths inside the active workspace. Do not
weaken it. Introduce a narrowly scoped, read-only external repository resolver
for this feature.

Given `repository_path`, the resolver must:

1. require a non-empty absolute path to an existing directory;
2. resolve the Git top-level directory;
3. reject the current workspace's own Git root;
4. collect only bounded Git metadata needed by the memory record:
   origin remote, HEAD commit, current branch, and dirty/clean state;
5. validate every evidence path lexically and canonically beneath that external
   Git root, including protection against `..`, symlink, and junction escapes;
6. never write to the external root;
7. never expose a generic "read arbitrary external file" MCP operation.

Prefer fixed `git -C <path> ...` invocations through `std::process::Command` or
an existing suitable helper. Never build a shell command from the supplied
path. Bound and validate subprocess output before persisting it.

Normalize remote identities across common HTTPS, SSH URL, and SCP-style Git
forms. Remove a trailing `.git` and insignificant trailing slash. Treat
credentials, query strings, fragments, or token-like material as unsafe:
reject or sanitize them before persistence, with tests. Do not mistake the
normal `git@host:owner/repository.git` SSH form for an embedded HTTP password.

## Identity and deduplication

Use this order:

1. normalized origin remote;
2. canonical local Git root on the current machine;
3. explicit `memory_id` when updating a repository that moved or changed
   remote.

Required behavior:

- two clones of the same remote update one memory;
- repositories with the same directory/name but different remotes remain
  separate;
- name alone must never cause an automatic merge;
- a moved clone updates `repository_path` without changing the memory ID;
- multiple records matching one identity are an error and produce a diagnostic;
- ambiguous identity refuses the mutation without guessing;
- an archived record is never reactivated implicitly;
- updates append an encounter and increment `encounter_count` instead of
  replacing encounter history;
- `created` is immutable; `updated` and `last_seen` advance on a successful
  encounter.

All mutations must use the workspace mutation lock and atomic file writes
already established in `lmbrain-core`.

## Core implementation

Add:

```text
lmbrain-core/src/memory.rs
```

Public operations:

- `list_memories`
- `read_memory`
- `remember_project`
- `archive_memory`

Export the domain and operations from `lmbrain-core/src/lib.rs`.

Extend the existing project digest with a bounded summary:

```json
{
  "memory": {
    "total": 4,
    "active": 3,
    "recent": [
      {
        "id": "MEM-001",
        "name": "Diorama",
        "relationship": "integration",
        "last_seen": "2026-09-18T12:30:00+02:00"
      }
    ]
  }
}
```

Return at most five recent active summaries. Do not embed full encounter bodies
in `lite_digest`.

Every successful create, update, or archive must append one concise `LOG.md`
line with `kind: memory` and target `MEM-NNN`. Update the documented target
contract so `MEM-NNN` is valid alongside milestone and task targets.

Extend diagnostics with stable codes for at least:

- malformed memory documents;
- duplicate repository identities;
- invalid persisted evidence.

Do not treat a repository unavailable on this machine as a diagnostic failure.

## MCP commands

Add four tools to `lmbrain-mcp/src/registry.rs` and the user-facing MCP catalog.

### `lite_memory_list`

Read-only. Return summaries, newest `last_seen` first. Support optional:

- text query across name, summary, relevance, tags, remote, and path;
- status;
- relationship;
- tag;
- bounded limit.

Default to active records unless the caller explicitly requests archived or
all records.

### `lite_memory_get`

Read-only. Require a canonical `MEM-NNN` and return the complete parsed memory,
including encounters and Markdown body.

### `lite_memory_remember`

Create or update a memory. Input contract:

```json
{
  "repository_path": "E:/Git/Diorama",
  "memory_id": null,
  "relationship": "integration",
  "summary": "Local coding-agent host.",
  "relevance": "LMBrain Lite launches and configures it.",
  "observation": "It reads the workspace .mcp.json directly.",
  "evidence": [
    {
      "path": "README.md",
      "note": "Documents MCP discovery."
    }
  ],
  "tags": ["agent-host"],
  "context": "M-03/T-02",
  "trigger": "autonomous",
  "by": "lead"
}
```

Rules:

- `repository_path`, `observation`, and at least one evidence item are required
  for every call;
- `relationship`, `summary`, and `relevance` are required when creating;
- on update, omitted descriptive fields preserve their prior values;
- blank values never erase an existing field accidentally;
- use conditional validation in Rust if the JSON Schema cannot express the
  create/update distinction clearly;
- return whether the result was `created` or `updated`, the ID, path, and parsed
  current record.

### `lite_memory_archive`

Require a `memory_id`, non-empty reason, and actor. Change `active` to
`archived`, preserve the record, append provenance, and log the action.
Archiving an already archived memory should be idempotent or return a clear
no-op result; it must not corrupt or duplicate history.

### Sub-agent authority

Read commands are available to every session. Memory mutations belong to the
lead. When `LMBRAIN_SUBAGENT` identifies a sub-agent session,
`lite_memory_remember` and `lite_memory_archive` must refuse before writing.
Test the refusal explicitly.

Update:

- `lmbrain-mcp/src/registry.rs`
- `lmbrain-mcp/src/lib.rs` tests
- `lmbrain-mcp/tests/protocol.rs`
- `src/lib/mcpCatalog.ts` and its category type
- `kit/.lmbrain-lite/mcp/README.md`

Use a dedicated `Memory` category in the app's MCP page.

## Lead contract and operator documentation

Update `kit/.lmbrain-lite/AGENT.md` with:

- the autonomy and non-scanning rules above;
- the difference between knowledge and project memory;
- the evidence requirement;
- recall behavior when a task names a repository, path, remote, or known
  integration;
- the rule that sub-agents report observations to the lead instead of writing
  memory;
- the rule that memory does not create delivery work automatically.

Update `kit/.lmbrain-lite/OPERATOR.md` so the operator knows:

- how to explicitly ask the lead to remember a repository;
- that the lead may capture a relevant encounter autonomously;
- that the Project Memory page is read-only;
- that the external repository is never modified;
- that local paths may be unavailable on another machine.

Update all kit layout and tool lists in:

- `kit/.lmbrain-lite/README.md`
- `kit/.lmbrain-lite/memory/README.md`
- `kit/.lmbrain-lite/mcp/README.md`
- `docs/blueprint.md`
- root `README.md`

Keep documentation in the repository's established English voice.

## Tauri snapshot, Wiki, search, and generated types

The app has no Project Memory write command. The page reads the normal workspace
snapshot and refreshes through the existing Markdown watcher.

Extend `WorkspaceSnapshot` with:

```rust
pub memories: Vec<ProjectMemory>
```

Extend project statistics with a memory count.

Add `memory` to the Wiki content directories and add a `Memory` variant to
`WikiNodeKind`. Memory files must then participate in:

- the Wiki tree;
- full-brain search;
- wikilink indexing and the graph where applicable.

Update:

- `src-tauri/src/models/workspace.rs`
- `src-tauri/src/models/statistics.rs`
- `src-tauri/src/models/wiki.rs`
- `src-tauri/src/commands/snapshot.rs`
- `src-tauri/tests/export_types.rs`
- `src/types/generated.ts` through the documented generator, never by manually
  editing generated declarations

The existing watcher already observes Markdown recursively under
`.lmbrain-lite/`; keep that architecture unless a failing test proves a change
is necessary.

## Project Memory page

Add:

```text
src/components/Memory/MemoryView.tsx
src/components/Memory/MemoryView.css
```

Add the `memory` app view and place **Project Memory** in the sidebar after Wiki
and before Graph. Add a matching icon consistent with the existing inline SVG
system.

The page is read-only and must include:

- search across name, summary, relevance, tags, remote, and local path;
- filters for relationship, status, tag, and local availability;
- compact cards displaying ID, name, relationship, status, summary, relevance,
  tags, last seen, encounter count, and availability;
- an accessible detail dialog with the full Markdown and encounter provenance;
- a persistent read-only explanation telling the operator to ask the lead to
  remember or update a project;
- the established loading, error, empty, filtered-empty, and refresh states;
- keyboard focus restoration and Escape-to-close behavior consistent with the
  Dream Journal detail dialog.

Do not add Create, Edit, Delete, or Archive controls. Copying a repository path
or a suggested lead prompt is acceptable but optional; it must not mutate
state.

Integrate the collection into:

- `src/types/index.ts` (`AppView`)
- `src/components/Layout/navItems.ts`
- `src/components/Layout/AppShell.tsx`
- `src/components/Shared/Icon.tsx`
- `src/components/CommandPalette.tsx` through the existing nav list
- `src/context/WorkspaceContext.tsx`
- `src/lib/unreadState.ts`
- `src/dev/mockIpc.ts`

Add Project Memory to the unread-page model. A memory's unread signature should
use its stable identity plus status, updated timestamp, and malformed state.
Opening the page marks the current collection as read, following the existing
policy. The initial load of a workspace must seed existing memories as read,
again following existing behavior.

## Kit migration from 0.2.1 to 0.2.2

Update `lmbrain-core/src/kit_migration.rs` so:

- `memory/README.md` is included among kit-owned README files;
- everything else beneath `memory/` is protected project state;
- a migration can add the new README and directory to a 0.2.1 project;
- existing `memory/projects/*.md` files can never appear in a replacement plan;
- migration tests prove memory bytes survive unchanged.

Update `src/lib/migrationPrompt.ts` and `kit/.lmbrain-lite/UPGRADING.md` with the
same ownership contract. The manual migration prompt must list
`memory/README.md` as kit-owned and memory records as protected.

There is no data backfill. The `projects/` directory is created by the first
successful memory mutation.

## Version and changelog work

The desktop app, core, sidecar, and kit share one version. Set all of these to
`0.2.2`:

- `package.json`
- `src-tauri/Cargo.toml`
- `lmbrain-core/Cargo.toml`
- `lmbrain-mcp/Cargo.toml`
- `kit/.lmbrain-lite/VERSION`

Run the documented offline Cargo workspace update so `Cargo.lock` follows.

Add release entries to:

- root `CHANGELOG.md`
- `kit/.lmbrain-lite/CHANGELOG.md`

Update `docs/README.md` to link this implementation document if that remains
useful after implementation. Do not remove the brief from the delivered branch;
it is review context for the pull request.

## Required tests

### Core tests

Cover at least:

- creation of `MEM-001`;
- update of an existing record;
- same remote from two clone paths deduplicates;
- same repository name with different remotes stays distinct;
- an external repository without `.lmbrain*` works;
- the current workspace root is rejected;
- a non-Git directory is rejected;
- moved repository path updates without changing the ID;
- unsafe remote credentials are not persisted;
- absolute, parent-traversing, symlink, and junction evidence escapes are
  rejected where the platform supports the case;
- malformed records remain visible as malformed;
- duplicate identity produces a diagnostic and refuses mutation;
- archive behavior and no implicit reactivation;
- recent-memory ordering and five-item digest bound;
- unavailable local path remains valid project state;
- memory records survive kit migration byte-for-byte.

Use temporary Git repositories in tests. Keep tests cross-platform and avoid
shell-specific command strings.

### MCP tests

Cover:

- all four tools appear in `tools/list`;
- create, update, list, get, and archive round trip;
- conditional create validation;
- invalid input leaves existing bytes unchanged;
- sub-agent read succeeds;
- sub-agent mutation is rejected before any write.

### Tauri/model tests

Cover:

- snapshot includes memories;
- project statistics include the count;
- Wiki tree exposes the memory area;
- search/wikilink behavior includes memory files;
- generated TypeScript declarations remain synchronized.

### Frontend tests

Add `src/__tests__/MemoryView.test.tsx` and any focused unread-state tests needed
to cover:

- cards and filters;
- search;
- active and archived states;
- local path available/unavailable;
- malformed record treatment;
- accessible detail dialog;
- Escape close and focus restoration;
- empty, filtered-empty, loading, and error states;
- read-only messaging and absence of mutation buttons;
- navigation and unread badge integration.

Update mocks and existing type-drift tests rather than weakening them.

## Acceptance scenarios

The implementation is complete only when all of these hold:

1. The operator tells the lead to remember a locally cloned repository, the
   lead calls `lite_memory_remember`, and one `MEM-NNN` record appears on the
   page without manual file editing.
2. During authorized work, the lead inspects an external repository, finds a
   relevant evidence-backed fact, and records it with `trigger: autonomous`
   without requiring another prompt.
3. Encountering another clone of the same remote appends to the existing memory
   instead of creating a duplicate.
4. A future session sees the bounded memory summary in `lite_digest` and can
   retrieve relevant details with list/get.
5. The external repository receives no writes.
6. LMBrain Lite performs no background repository discovery or disk scan.
7. Repositories with no LMBrain metadata work normally.
8. The app page exposes no mutation controls.
9. A 0.2.1 kit migrates to 0.2.2 without changing any memory record.
10. App, core, sidecar, and bundled kit all report `0.2.2`.

## Verification gate

Run all of these from the repository root and fix failures attributable to the
branch:

```text
node scripts/check-version.mjs
corepack pnpm lint
corepack pnpm test
corepack pnpm build
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo build --release -p lmbrain-lite-mcp
```

Regenerate TypeScript declarations using the repository's documented command
after changing Rust models:

```text
cargo test -p lmbrain --test export_types -- --ignored
```

Then rerun the generated-type synchronization test as part of the full Rust
gate.

Also exercise the browser mock at `http://localhost:5173/?mock` when practical
and visually inspect Project Memory at the application's supported minimum
window size. Record manual verification in the pull request body; do not claim
it if it was not performed.

## Implementation order

Use this order unless code-level dependencies require a small adjustment:

1. Freeze the persisted schema and add core models/parsing.
2. Implement external Git resolution, safety checks, deduplication, mutations,
   logging, diagnostics, and core tests.
3. Add the four MCP tools, sub-agent authority checks, and protocol tests.
4. Extend digest, snapshot, statistics, Wiki, search, and generated types.
5. Build the read-only Project Memory page and unread integration.
6. Update the lead/operator contracts and all kit documentation.
7. Implement and test the 0.2.1-to-0.2.2 migration protections.
8. Bump versions, update changelogs, run the complete gate, commit, push, and
   open the pull request.

Do not reduce the scope silently when a test or design edge case is difficult.
Implement the safe behavior described here or document a genuine blocker for
the operator. Leave the final code and pull request ready for independent
review.
