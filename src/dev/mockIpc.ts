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
  },
];
const visualSubagents = [
  {
    id: "SA-01", task: "M-02/T-03", title: "Refresh-token rotation", name: "refresh-token-rotation", tier: "implementation", state: "pending",
    created: "2026-09-05T10:12", updated: "2026-09-05T10:12", by: "lead",
    files: ["src/auth/refresh.ts", "src/auth/refresh.test.ts"],
    brief: "Implement rotation of refresh tokens on every use. The contract is in knowledge/auth.md; keep the existing session cookie shape.",
    done_when: "vitest passes and the new test covers a reused token.",
    queued: false, session_id: null, host: null, model: null, declined_reason: null, closed_reason: null,
    host_session_id: null, rework_of: null, route: null, context_reused: null, awaiting_review: false,
    worktree: null, worktree_requested: false,
    path: ".lmbrain-lite/subagents/SA-01.md", malformed: false,
  },
  {
    id: "SA-02", task: "M-02", title: "Audit dependencies", name: "audit-dependencies", tier: "research", state: "declined",
    created: "2026-09-04T16:40", updated: "2026-09-04T16:45", by: "lead", files: [],
    brief: "List every dependency with a known advisory.", done_when: "A table in knowledge/deps.md.",
    queued: false, session_id: null, host: null, model: null, declined_reason: "Not now: finish M-02 first", closed_reason: null,
    host_session_id: null, rework_of: null, route: null, context_reused: null, awaiting_review: false,
    worktree: null, worktree_requested: false,
    path: ".lmbrain-lite/subagents/SA-02.md", malformed: false,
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
  milestone("M-04", "Export to CSV", "proposed", 4, "Any list can be exported; large exports run in the background.", [["T-01", "Export job table", "open"], ["T-02", "CSV streamer", "open"], ["T-03", "S3 upload + signed link", "open"], ["T-04", "Email when ready", "open"]]),
];

const log = [
  ["2026-09-04T11:52", "lead", "M-02/T-06", "task", "blocked: needs ATLAS_STAGING_KEY — Deploy to staging"],
  ["2026-09-04T11:51", "lead", null, "note", "set: Deploy to staging needs the ATLAS_STAGING_KEY secret"],
  ["2026-09-04T11:44", "lead", "M-02", "test", "refresh endpoint + tests, 6 passing"],
  ["2026-09-04T11:44", "lead", "M-02/T-05", "task", "done — Refresh endpoint with rotation"],
  ["2026-09-04T11:20", "sub:tests", "M-02", "test", "vitest 41 passed, 0 failed"],
  ["2026-09-04T10:58", "lead", "M-02", "decision", "refresh tokens rotate per family; reuse invalidates family"],
  ["2026-09-04T09:30", "operator", "M-03", "status", "proposed -> approved"],
  ["2026-09-04T09:05", "lead", "M-03", "milestone", "created 'Admin dashboard' with 4 tasks (proposed)"],
].map(([timestamp, by, target, kind, message]) => ({ timestamp: timestamp!, by: by!, target: target ?? null, kind: kind!, message: message! }));

function digest(): ProjectDigest {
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
    note: { text: "Deploy to staging needs the ATLAS_STAGING_KEY secret. I cannot run T-06 until it is set.", by: "lead", updated: "2026-09-04" },
    memory: { total: 0, active: 0, recent: [] },
    diagnostics: [{ schema_version: "1", id: "DIAG-demo", code: "milestone-multiple-active", severity: "warning", artifact_id: null, path: ".lmbrain-lite/milestones", message: "Two milestones are active (demo)", next_action: "Keep one milestone active; move the other back to approved.", fixability: "governed-mutation" }],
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

const roadmap = (): Roadmap => ({ title: "Roadmap", milestones: [...milestones].sort((a, b) => a.priority - b.priority), diagnostics: [] });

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
      case "list_recent_workspaces": return recent;
      case "remove_recent_workspace": return null;
      case "open_workspace": return String(a.path).includes("infra") ? { ...workspace, path: String(a.path), name: "infra-terraform", health: "none", kit_version: "", milestone_count: 0, task_count: 0, active_milestone: null } : workspace;
      case "initialize_workspace_kit": return workspace;
      case "prepare_pi_integration": return { status: "ready", message: "ok" };
      case "get_git_info": return { branch: "feat/login", is_clean: false, current_commit: "a41c9e2" };
      case "start_watcher": case "stop_watcher": return null;
      case "watcher_status": return true;
      case "session_list": return [{ id: "s1", label: "Lead · Claude Code", host: "claude", route: "native", model: null, status: "running", exit_code: null, subagent_request: null, host_session_id: null, worktree: null }];
      case "subagent_list": return visualSubagents;
      case "get_insights": return {
        generated_at: "2026-09-05T12:00",
        activity: { buckets: [
          { day: "2026-09-01", total: 3, by_kind: [{ kind: "lead", count: 2 }, { kind: "operator", count: 1 }] },
          { day: "2026-09-02", total: 5, by_kind: [{ kind: "lead", count: 4 }, { kind: "sub", count: 1 }] },
          { day: "2026-09-04", total: 2, by_kind: [{ kind: "lead", count: 2 }] },
        ], span_days: 4, denominator: 10, enough: true },
        lead_time: { milestones: [{ id: "M-01", title: "Login", created: "2026-09-01", done_at: "2026-09-04T09:00", days: 3.4, confidence: "logged" }], excluded: [], median_days: 3.4, denominator: 1, low_confidence: 0 },
        stalled: { blocked_tasks: [], active: [{ id: "M-02", title: "Search", last_entry: "2026-09-04T18:00", days_idle: 0.7, stalled: false }], stalled_after_days: 21 },
        actors: { actors: [{ actor: "lead", kind: "lead", entries: 8, targets_touched: 5 }, { actor: "sub:tests", kind: "sub", entries: 1, targets_touched: 1 }, { actor: "operator", kind: "operator", entries: 1, targets_touched: 1 }], denominator: 10 },
        cadence: { last_entry: "2026-09-04T18:00", hours_since_last: 18, longest_gap_hours: 40, longest_gap_from: "2026-09-02T18:00", longest_gap_to: "2026-09-04T10:00", enough: true },
        delegation: { total: 2, by_state: [{ key: "declined", count: 1 }, { key: "pending", count: 1 }], by_tier: [{ key: "implementation", count: 1 }, { key: "research", count: 1 }], by_host: [], reworks: 0, context_not_reused: 0 },
        worktrees: null,
        reliability: { log_lines_parsed: 10, unparseable_timestamps: 0, milestones_total: 2, milestones_without_created: 0, done_without_logged_transition: 0, malformed_milestones: 0, notes: [] },
      };
      case "browser_status": return { state: "not-started", reason: null, url: null, title: null, history: [], headed: true, workspace: null };
      case "browser_start": return { state: "stopped", reason: "no Chromium in the mock", url: null, title: null, history: [], headed: true, workspace: null };
      case "browser_stop": return { state: "stopped", reason: "stopped by the operator", url: null, title: null, history: [], headed: true, workspace: null };
      case "get_subagent_settings": return { max_concurrent: 2 };
      case "get_code_index_status": return mockCodeIndexStatus();
      case "get_code_index_settings": case "set_tokensave_bin": return { enabled: true, tokensave_bin: (a.path as string | null) ?? null, disabled_workspaces: [] };
      case "set_code_index_enabled": return { enabled: a.scope === "global" ? Boolean(a.enabled) : true, tokensave_bin: null, disabled_workspaces: [] };
      case "code_index_check_again": return mockCodeIndexStatus().binary;
      case "code_index_sync": case "code_index_rebuild": return null;
      case "get_pulse_data": return digest();
      case "get_roadmap": return roadmap();
      case "get_project_log": return log;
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
