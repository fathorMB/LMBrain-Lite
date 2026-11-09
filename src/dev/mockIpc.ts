import { MOCK_MCP_TOOL_CATALOG } from "./mcpToolCatalog.generated";
import { codeHistoryFixture, codeNoteFixture, codeSnapshotFixture } from "./codeAnalysisFixture";
import { recentWorkspacesFixture, workspaceCardFixture } from "./workspaceCardFixture";
const visualFeedback = {
  schema_version: "1",
  path: ".lmbrain/reports/lmbrain-kit-feedback.md",
  updated: "2026-07-31",
  total: 3,
  counts_by_category: { usability: 2, compatibility: 1 },
  counts_by_severity: { high: 1, medium: 2 },
  notes: [
    {
      id: "KIT-NOTE-001", timestamp: "2026-07-30", lmbrain_version: "3.1.4", category: "usability", severity: "medium",
      summary: "Current note", observed_behavior: "Current behavior", expected_behavior: "Expected behavior", impact: "Medium impact",
      evidence: "Evidence", workaround: null, suggested_improvement: null, related_note: null, actor: "AGENT-LEAD",
    },
    {
      id: "KIT-NOTE-002", timestamp: "2026-07-29", lmbrain_version: "3.1.3", category: "compatibility", severity: "high",
      summary: "Older note", observed_behavior: "Older behavior", expected_behavior: "Expected behavior", impact: "High impact",
      evidence: "Evidence", workaround: null, suggested_improvement: null, related_note: null, actor: "AGENT-LEAD",
    },
    {
      id: "KIT-NOTE-003", timestamp: "2026-07-28", lmbrain_version: "3.1.4", category: "usability", severity: "medium",
      summary: "Second current note", observed_behavior: "Current behavior", expected_behavior: "Expected behavior", impact: "Medium impact",
      evidence: "Evidence", workaround: null, suggested_improvement: null, related_note: null, actor: "AGENT-LEAD",
    },
  ],
};
const visualHarnesses = [
  {
    host: "claude",
    label: "Claude Code",
    state: "installed",
    executable: "C:\\Tools\\claude.exe",
    version: "2.1.206",
    detail: null,
    probed_at: "2026-07-11T10:00:00+02:00",
    install_url: "https://example.com/claude",
    install_command: "npm install -g @anthropic-ai/claude-code",
    self_updatable: true,
  },
  {
    host: "codex",
    label: "Codex",
    state: "missing",
    executable: null,
    version: null,
    detail: "`codex` was not found on PATH",
    probed_at: "2026-07-11T10:00:00+02:00",
    install_url: "https://github.com/openai/codex#installing-and-running-codex-cli",
    install_command: "npm install -g @openai/codex",
    self_updatable: true,
  },
];
// Dev-only Tauri IPC mock so the UI can be exercised in a plain browser:
// open http://localhost:5173/?mock . Sample data only; never bundled in
// production builds (guarded by import.meta.env.DEV in main.tsx).
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import type {
  Milestone,
  ProjectDigest,
  CodeIndexState,
  CodeIndexStatus,
  Roadmap,
  WorkspaceInfo,
  WorkspaceSnapshot,
  WorkspaceSummary,
  WikiTree,
} from "../types";

const milestone = (id: string, title: string, status: string, priority: number, outcome: string, tasks: Array<[string, string, "open" | "done" | "blocked", string?]>): Milestone => {
  const t = tasks.map(([tid, tt, state, reason], line) => ({ id: tid, title: tt, state, reason: reason ?? null, line }));
  const done = t.filter((x) => x.state === "done").length;
  const blocked = t.filter((x) => x.state === "blocked").length;
  return {
    id, title, status, priority, outcome, tasks: t, path: `.lmbrain-lite/milestones/${id}.md`, created: "2026-09-01", updated: "2026-09-04",
    total: t.length, done, blocked, progress: t.length ? done / t.length : 0, malformed: false,
  };
};

const milestones: Milestone[] = [
  milestone("M-01", "Project skeleton", "done", 1, "Fastify service boots, CI runs tests, Postgres migrations in place.", [["T-01", "Fastify app + health route", "done"], ["T-02", "Postgres + Kysely setup", "done"], ["T-03", "CI workflow with tests", "done"], ["T-04", "Migration runner", "done"]]),
  milestone("M-02", "Login flow", "active", 2, "Users can sign in, stay signed in, and sign out on every device.", [["T-01", "Login form + validation", "done"], ["T-02", "Password hashing (argon2)", "done"], ["T-03", "Access token issue", "done"], ["T-04", "Session table + repo", "done"], ["T-05", "Refresh endpoint with rotation", "done"], ["T-06", "Deploy to staging", "blocked", "needs ATLAS_STAGING_KEY"], ["T-07", "Logout everywhere", "open"], ["T-08", "Rate limit login attempts", "open"]]),
  milestone("M-03", "Admin dashboard", "approved", 3, "Operators see users, sessions, and can revoke access.", [["T-01", "Admin role + policy", "open"], ["T-02", "Users list + search", "open"], ["T-03", "Session revoke action", "open"], ["T-04", "Audit log view", "open"]]),
  milestone("M-06", "SSO with SAML", "dropped", 6, "Enterprise sign-in through SAML.", [["T-01", "SAML metadata endpoint", "open"], ["T-02", "Assertion parser", "open"]]),
  milestone("M-05", "Audit trail", "approved", 5, "Every admin action is recorded and can be searched.", [["T-01", "Audit event table", "open"], ["T-02", "Write events from the admin API", "open"]]),
  milestone("M-04", "Export to CSV", "proposed", 4, "Any list can be exported; large exports run in the background.", [["T-01", "Export job table", "open"], ["T-02", "CSV streamer", "open"], ["T-03", "S3 upload + signed link", "open"], ["T-04", "Email when ready", "open"]]),
];

const pad2 = (value: number) => String(value).padStart(2, "0");
/** A log timestamp `minutes` before now, in the local format of `LOG.md`, so the relative times look live. */
const ago = (minutes: number) => {
  const at = new Date(Date.now() - minutes * 60_000);
  return `${at.getFullYear()}-${pad2(at.getMonth() + 1)}-${pad2(at.getDate())}T${pad2(at.getHours())}:${pad2(at.getMinutes())}`;
};
const DAY = 24 * 60;

/** `?mock&pulse=empty` shows Pulse for a new project: no milestone, no log, no note, no diagnostics. */
const emptyPulse = () => {
  const query = new URLSearchParams(window.location.search);
  return query.get("pulse") === "empty" || query.get("roadmap") === "empty";
};

const log = ([
  [12, "lead", "M-02/T-06", "task", "blocked: needs ATLAS_STAGING_KEY — Deploy to staging"],
  [13, "lead", null, "note", "set: Deploy to staging needs the ATLAS_STAGING_KEY secret"],
  [20, "lead", "M-02", "commit", "a41c9e2 feat(auth): refresh token rotation"],
  [20, "lead", "M-02", "test", "refresh endpoint + tests, 6 passing"],
  [21, "lead", "M-02/T-05", "task", "done — Refresh endpoint with rotation"],
  [44, "sub:tests", "M-02", "test", "vitest 41 passed, 0 failed"],
  [66, "lead", "M-02", "decision", "refresh tokens rotate per family; reuse invalidates family"],
  [150, "operator", "M-03", "status", "proposed -> approved"],
  [175, "lead", "M-03", "milestone", "created 'Admin dashboard' with 4 tasks (proposed)"],
  [DAY + 200, "lead", "M-02/T-04", "task", "done — Session table + repo"],
  [2 * DAY + 90, "lead", "M-02/T-03", "task", "done — Access token issue"],
  [3 * DAY + 30, "lead", "M-01", "release", "v0.1.0 tagged"],
  [3 * DAY + 60, "lead", "M-02/T-08", "task", "added 'Rate limit login attempts'"],
  [3 * DAY + 61, "lead", "M-02/T-07", "task", "added 'Logout everywhere'"],
  [4 * DAY, "operator", "M-02", "status", "approved -> active"],
  [4 * DAY + 300, "lead", "M-02/T-02", "task", "done — Password hashing (argon2)"],
  [5 * DAY, "lead", "M-02/T-01", "task", "done — Login form + validation"],
  [5 * DAY + 60, "lead", "M-01", "status", "active -> done"],
  [5 * DAY + 90, "lead", "M-01/T-04", "task", "done — Migration runner"],
  [6 * DAY, "lead", "M-02", "milestone", "created 'Login flow' with 6 tasks (proposed)"],
  [6 * DAY + 200, "lead", "M-01/T-03", "task", "done — CI workflow with tests"],
  [7 * DAY, "lead", "M-01/T-02", "task", "done — Postgres + Kysely setup"],
  [8 * DAY, "lead", "M-01/T-01", "task", "done — Fastify app + health route"],
  [9 * DAY, "lead", "M-01", "milestone", "created 'Project skeleton' with 4 tasks (proposed)"],
] as Array<[number, string, string | null, string, string]>).map(([minutes, by, target, kind, message]) => ({ timestamp: ago(minutes), by, target, kind, message }));

/** The log lines per day of the last 14 days, for Insights and the Pulse sparkline. */
function activityBuckets() {
  const totals = [3, 0, 2, 5, 4, 0, 1, 6, 8, 3, 0, 4, 7, 9];
  return totals.flatMap((total, index) => {
    if (total === 0) return [];
    const day = ago((totals.length - 1 - index) * DAY).slice(0, 10);
    return [{ day, total, by_kind: [{ kind: "lead", count: Math.ceil(total * 0.7) }, { kind: "sub", count: Math.floor(total * 0.3) }] }];
  });
}

function digest(): ProjectDigest {
  if (emptyPulse()) {
    return {
      project: "Atlas API", kit_version: "0.1.0", milestones: [], active_milestone: null, next_milestone: null, open_tasks: [], blocked_tasks: [], recent_log: [], note: null,
      memory: { total: 0, active: 0, recent: [] }, diagnostics: [], total_tasks: 0, done_tasks: 0, progress: 0, writing_rules: "",
    };
  }
  const active = milestones.find((m) => m.status === "active") ?? null;
  const next = milestones.find((m) => m.status === "approved") ?? milestones.find((m) => m.status === "proposed") ?? null;
  const counted = milestones.filter((m) => m.status !== "dropped");
  const total = counted.reduce((a, m) => a + m.total, 0);
  const done = counted.reduce((a, m) => a + m.done, 0);
  const summary = (m: Milestone) => ({ id: m.id, title: m.title, status: m.status, priority: m.priority, total: m.total, done: m.done, blocked: m.blocked, progress: m.progress });
  return {
    project: "Atlas API",
    kit_version: "0.1.0",
    milestones: milestones.map(summary),
    active_milestone: active,
    next_milestone: next ? summary(next) : null,
    open_tasks: active ? active.tasks.filter((t) => t.state === "open").map((t) => ({ milestone_id: active.id, task_id: t.id, title: t.title, state: t.state, reason: t.reason })) : [],
    blocked_tasks: counted.flatMap((m) => m.tasks.filter((t) => t.state === "blocked").map((t) => ({ milestone_id: m.id, task_id: t.id, title: t.title, state: t.state, reason: t.reason }))),
    recent_log: log,
    note: { text: "Deploy to staging needs the ATLAS_STAGING_KEY secret. I cannot run T-06 until it is set.", by: "lead", updated: ago(13) },
    memory: { total: 0, active: 0, recent: [] },
    diagnostics: [
      { schema_version: "1", id: "DIAG-demo", code: "milestone-multiple-active", severity: "warning", artifact_id: null, path: ".lmbrain-lite/milestones", message: "Two milestones are active (demo)", next_action: "Keep one milestone active; move the other back to approved.", fixability: "governed-mutation" },
      { schema_version: "1", id: "DIAG-demo-2", code: "version-missing", severity: "error", artifact_id: null, path: ".lmbrain-lite/VERSION", message: "The kit VERSION file is missing (demo)", next_action: "Restore the kit VERSION file.", fixability: "manual" },
      { schema_version: "1", id: "DIAG-demo-3", code: "knowledge-stale", severity: "info", artifact_id: null, path: ".lmbrain-lite/knowledge", message: "Two knowledge pages are older than 30 days (demo)", next_action: "Ask the lead to review them.", fixability: "manual" },
    ],
    total_tasks: total,
    done_tasks: done,
    progress: total ? done / total : 0,
    writing_rules: "Talk to the operator in Italian or English. Write all brain text, code, code comments, documentation, commit messages and pull requests in ASD-STE100 Simplified Technical English.",
  };
}

/** `?mock&codeIndex=<state>` shows the Code Index card in that state (default: ready). */
function mockCodeIndexStatus(): CodeIndexStatus {
  const requested = new URLSearchParams(window.location.search).get("codeIndex") as CodeIndexState | null;
  const state: CodeIndexState = requested ?? "ready";
  const missing = state === "binary-missing";
  const outdated = state === "binary-outdated";
  return {
    state,
    workspace: String.raw`D:\Projects\atlas-api`,
    enabled_globally: true,
    enabled_for_workspace: state !== "disabled",
    binary: {
      found: !missing,
      executable: missing ? null : String.raw`C:\Users\dev\.cargo\bin\tokensave.exe`,
      source: missing ? null : "well-known",
      version: missing ? null : outdated ? "7.10.2" : "7.16.0",
      outdated,
      min_version: "7.16.0",
      detail: missing ? String.raw`tokensave is not on PATH or in the usual install locations (C:\Users\dev\.cargo\bin\tokensave.exe, C:\Users\dev\scoop\shims\tokensave.exe)` : null,
    },
    index: {
      present: state === "ready" || state === "syncing" || state === "failed",
      default_branch: "main",
      tracked_branches: 1,
      db_bytes: 18_400_000,
      db_modified: "2026-11-09T09:12:00+01:00",
    },
    entry: state === "ready" ? "owned" : "absent",
    last_sync: state === "ready" ? "2026-11-09T09:12:00+01:00" : null,
    last_error: state === "failed" ? "tokensave sync exited with Some(1)\nerror: cannot open .tokensave/tokensave.db" : null,
    job_started: state === "indexing" || state === "syncing" ? "2026-11-09T09:10:00+01:00" : null,
  };
}

const roadmap = (): Roadmap => ({ title: "Roadmap", milestones: emptyPulse() ? [] : [...milestones].sort((a, b) => a.priority - b.priority), diagnostics: [] });

const wikiTree: WikiTree = {
  root: {
    name: ".lmbrain-lite", path: ".lmbrain-lite", kind: "folder", count: 12,
    children: [
      { name: "knowledge", path: ".lmbrain-lite/knowledge", kind: "knowledge", count: 4, children: ["architecture", "codebase-map", "setup-and-run", "glossary"].map((n) => ({ name: n, path: `.lmbrain-lite/knowledge/${n}.md`, kind: "file", count: null, children: [] })) },
      { name: "milestones", path: ".lmbrain-lite/milestones", kind: "milestones", count: 4, children: milestones.map((m) => ({ name: m.id, path: m.path, kind: "file", count: null, children: [] })) },
      { name: "skills", path: ".lmbrain-lite/skills", kind: "skills", count: 2, children: ["run-tests", "release-checklist"].map((n) => ({ name: n, path: `.lmbrain-lite/skills/${n}.md`, kind: "file", count: null, children: [] })) },
      { name: "PROJECT", path: ".lmbrain-lite/PROJECT.md", kind: "file", count: null, children: [] },
      { name: "AGENT", path: ".lmbrain-lite/AGENT.md", kind: "file", count: null, children: [] },
    ],
  },
};

const wikilinkIndex: Record<string, string[]> = {
  "codebase-map": ["knowledge/architecture.md"],
  glossary: ["knowledge/architecture.md", "milestones/M-02.md"],
  architecture: ["PROJECT.md", "knowledge/setup-and-run.md", "milestones/M-02.md"],
  "run-tests": ["knowledge/setup-and-run.md", "milestones/M-02.md"],
  "setup-and-run": ["PROJECT.md", "milestones/M-01.md"],
  "m-02": ["milestones/M-03.md"],
  "release-checklist": ["milestones/M-03.md"],
};

const workspace: WorkspaceInfo = {
  path: "C:\\Git\\atlas-api", name: "atlas-api", kit_version: "0.1.0", health: "ok", diagnostics: [], branch: "feat/login", is_clean: false,
  milestone_count: 4, task_count: 20, active_milestone: "M-02", project_kit_version: "0.1.0", bundled_kit_version: "0.1.0", bundled_kit_path: "kit/.lmbrain-lite", kit_migration_status: "up-to-date", standard_project: null,
};
const recent: WorkspaceSummary[] = [
  { path: "C:\\Git\\atlas-api", name: "atlas-api", health: "ok", last_opened: "today 11:52", branch: null, is_clean: null },
  { path: "C:\\Git\\billing-worker", name: "billing-worker", health: "ok", last_opened: "yesterday", branch: null, is_clean: null },
  { path: "C:\\Git\\atlas-web", name: "atlas-web", health: "warn", last_opened: "2 days ago", branch: null, is_clean: null },
  { path: "C:\\Git\\infra", name: "infra-terraform", health: "none", last_opened: "last week", branch: null, is_clean: null },
  { path: "D:\\Projects\\docs-site", name: "docs-site", health: "ok", last_opened: "2 weeks ago", branch: null, is_clean: null },
];

export function installMockIpc() {
  mockWindows("main");
  let callbackId = 0;
  mockIPC(async (cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    switch (cmd) {
      case "plugin:event|listen": case "plugin:event|unlisten": case "plugin:window|on_close_requested": case "plugin:window|set_title": return ++callbackId;
      case "plugin:app|version": return "0.1.0-mock";
      case "list_recent_workspaces": return recentWorkspacesFixture(recent);
      case "get_workspace_card": return workspaceCardFixture(String(a.path), recent);
      case "remove_recent_workspace": return null;
      case "open_workspace": return String(a.path).includes("infra") ? { ...workspace, path: String(a.path), name: "infra-terraform", health: "none", kit_version: "", milestone_count: 0, task_count: 0, active_milestone: null } : workspace;
      case "initialize_workspace_kit": return workspace;
      case "prepare_pi_integration": return { status: "ready", message: "ok" };
      case "get_git_info": return { branch: "feat/login", is_clean: false, current_commit: "a41c9e2" };
      case "start_watcher": case "stop_watcher": return null;
      case "watcher_status": return true;
      case "get_code_history": return codeHistoryFixture();
      case "get_code_snapshot": return codeSnapshotFixture(typeof a.milestone === "string" ? a.milestone : null);
      case "get_code_note": return codeNoteFixture(typeof a.milestone === "string" ? a.milestone : null);
      case "open_workspace_file": return null;
      case "get_insights": return {
        generated_at: "2026-09-05T12:00",
        activity: { buckets: emptyPulse() ? [] : activityBuckets(), span_days: 4, denominator: 10, enough: true },
        lead_time: { milestones: [{ id: "M-01", title: "Login", created: "2026-09-01", done_at: "2026-09-04T09:00", days: 3.4, confidence: "logged" }], excluded: [], median_days: 3.4, denominator: 1, low_confidence: 0 },
        stalled: { blocked_tasks: [], active: [{ id: "M-02", title: "Search", last_entry: "2026-09-04T18:00", days_idle: 0.7, stalled: false }], stalled_after_days: 21 },
        actors: { actors: [{ actor: "lead", kind: "lead", entries: 8, targets_touched: 5 }, { actor: "sub:tests", kind: "sub", entries: 1, targets_touched: 1 }, { actor: "operator", kind: "operator", entries: 1, targets_touched: 1 }], denominator: 10 },
        cadence: { last_entry: "2026-09-04T18:00", hours_since_last: 18, longest_gap_hours: 40, longest_gap_from: "2026-09-02T18:00", longest_gap_to: "2026-09-04T10:00", enough: true },
        reliability: { log_lines_parsed: 10, unparseable_timestamps: 0, milestones_total: 2, milestones_without_created: 0, done_without_logged_transition: 0, malformed_milestones: 0, notes: [] },
      };
      case "get_code_index_status": return mockCodeIndexStatus();
      case "get_code_index_settings": case "set_tokensave_bin": return { enabled: true, tokensave_bin: (a.path as string | null) ?? null, disabled_workspaces: [] };
      case "set_code_index_enabled": return { enabled: a.scope === "global" ? Boolean(a.enabled) : true, tokensave_bin: null, disabled_workspaces: [] };
      case "code_index_check_again": return mockCodeIndexStatus().binary;
      case "code_index_sync": case "code_index_rebuild": return null;
      case "get_pulse_data": return digest();
      case "get_roadmap": return roadmap();
      case "get_project_log": return emptyPulse() ? [] : log;
      case "approve_milestone": { const m = milestones.find((x) => x.id === a.milestoneId); if (m) m.status = "approved"; return m; }
      case "reorder_milestones": { (a.milestoneIds as string[]).forEach((id, i) => { const m = milestones.find((x) => x.id === id); if (m) m.priority = i + 1; }); return milestones.map((m) => ({ id: m.id, title: m.title, status: m.status, priority: m.priority, total: m.total, done: m.done, blocked: m.blocked, progress: m.progress })); }
      case "get_workspace_snapshot": {
        const snapshot: WorkspaceSnapshot = {
          pulse: digest(), roadmap: roadmap(), dreams: [], memories: [], diagnostics: digest().diagnostics,
          skills: [{ id: "SKILL-001", title: "Run the test suite", status: "active", kind: "verification", risk: "low", applies_to: ["all"], commands: ["pnpm test:db:up", "pnpm test", "pnpm test:db:down"], tags: [], body: "", path: ".lmbrain-lite/skills/run-tests.md", updated: "2026-09-02", malformed: false }],
          statistics: { milestones_total: 4, milestones_by_status: [], tasks_total: 20, tasks_done: 9, tasks_blocked: 1, tasks_by_state: [], progress: 0.45, log_entries: 8, dreams: 0, memories: 0, skills: 1, diagnostics_total: 1, diagnostics_by_severity: [] },
        };
        return snapshot;
      }
      case "get_kit_feedback": return visualFeedback;
      case "get_dreams": return [];
      case "get_wiki_tree": return wikiTree;
      case "get_wikilink_index": return wikilinkIndex;
      case "get_wiki_page": return { path: String(a.path), name: String(a.path).split("/").pop()?.replace(/\.md$/, "") ?? "", content_html: "# Architecture\n\nAtlas API is a single Fastify service in front of Postgres. See [[codebase-map]] and [[glossary]].\n\n## Request flow\n\n```\nclient → api → core → infra\n```", frontmatter: { updated: "2026-09-03" }, wikilinks: ["codebase-map", "glossary"], backlinks: [], updated: "2026-09-03", word_count: 42 };
      case "search_content": return [{ path: "knowledge/architecture.md", snippet: "Atlas API is a single Fastify service…" }];
      case "get_harness_approval_status": return { state: "unconfigured", manifest_digest: null, approved_digest: null, approved_at: null, approved_by: null, workspace_fingerprint: "x" };
      case "plan_harness_configuration": return { manifest_digest: "", hosts: [], has_conflicts: false };
      case "get_harness_drift": return [];
      case "mcp_tool_catalog": return MOCK_MCP_TOOL_CATALOG;
      case "mcp_other_servers": return [
        { name: "tokensave", host: "claude-code", file: ".mcp.json", command: "C:\\Tools\\tokensave.exe", args: ["serve", "--path", "C:\\Git\\atlas-api"], written_by: "app", purpose: "Code Index" },
        { name: "github", host: "claude-code", file: ".mcp.json", command: "npx", args: ["-y", "@modelcontextprotocol/server-github"], written_by: "operator", purpose: null },
        { name: "tokensave", host: "codex", file: ".codex/config.toml", command: "tokensave", args: ["serve"], written_by: "operator", purpose: null },
      ];
      case "mcp_status": {
        const now = Math.floor(Date.now() / 1000);
        return {
          registration: "registered",
          command: "C:\\Program Files\\LMBrain Lite\\lmbrain-lite-mcp.exe",
          command_resolves: true,
          hosts: [
            { host: "claude-code", file: ".mcp.json", state: "written", detail: null },
            { host: "codex", file: ".codex/config.toml", state: "written", detail: null },
          ],
          problems: [],
          connections: [
            { pid: 18244, host: "claude-code", client_name: "claude-code", client_version: "2.1.0", started: now - 1500, last_tool: "lite_context", last_call: now - 12 },
            { pid: 20112, host: "codex", client_name: "codex-mcp-client", client_version: "0.144.1", started: now - 240, last_tool: null, last_call: null },
          ],
        };
      }
      case "get_design_mockups": return [];
      case "get_git_details": return { branch: "feat/login", current_commit: "a41c9e2", ahead: 2, behind: 0, remote_url: null, owner: null, repo: null, files: [] };
      case "get_git_worktrees": return [];
      case "get_github_pat_configured": return false;
      case "get_claude_eli5_preference": return { enabled: false };
      case "probe_harnesses": return visualHarnesses;
      default:
        console.warn("[mock] unhandled command", cmd, args);
        return null;
    }
  });
  // mockIPC installs `invoke` only; event listeners also need transformCallback.
  const internals = (window as unknown as { __TAURI_INTERNALS__: Record<string, unknown> }).__TAURI_INTERNALS__;
  internals.transformCallback = (callback?: (response: unknown) => void) => {
    const id = ++callbackId;
    (window as unknown as Record<string, unknown>)[`_${id}`] = callback;
    return id;
  };
}
