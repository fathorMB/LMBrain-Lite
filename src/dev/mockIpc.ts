import { codeHistoryFixture, codeNoteFixture, codeSnapshotFixture } from "./codeAnalysisFixture";
import { recentWorkspacesFixture, workspaceCardFixture } from "./workspaceCardFixture";
import { emptyWikiTree, wikiOverviewFixture, wikiPageFixture } from "./wikiFixture";
import { memoriesFixture } from "./memoryFixture";
import { insightsFixture } from "./insightsFixture";
import { dreamsFixture } from "./dreamsFixture";
import { feedbackFixture } from "./feedbackFixture";
import { designDetailsFixture, designMockupsFixture } from "./designFixture";
import { visualReviewFixture } from "./visualReviewFixture";
import { lookBoardFixture } from "./lookBoardFixture";
import { sceneRunFixture, scenesFixture } from "./scenesFixture";
import { perfFixture } from "./perfFixture";
import { peeringDigestFixture, peeringStatusFixture } from "./peeringFixture";
import { assetsFixture } from "./assetsFixture";
import { skillsFixture, skillsLogFixture } from "./skillsFixture";
import { harnessUpdateFixture, kitChangelogFixture, kitVersionsFixture, updateStatusFixture } from "./settingsFixture";
import { gitDetailsFixture, gitFileDiffFixture, gitWorktreesFixture, githubDashboardFixture, githubTokenFixture, repositoryLogFixture } from "./repositoryFixture";
import { harnessApprovalFixture, harnessDriftFixture, harnessPlanFixture, mcpCatalogFixture, mcpServersFixture, mcpStatusFixture } from "./mcpFixture";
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
  TaskState,
  WorkspaceInfo,
  WorkspaceSnapshot,
  WorkspaceSummary,
  WikiTree,
} from "../types";

const milestone = (id: string, title: string, status: string, priority: number, outcome: string, tasks: Array<[string, string, TaskState, string?, string[]?]>): Milestone => {
  const t = tasks.map(([tid, tt, state, reason, waits], line) => ({ id: tid, title: tt, state, reason: reason ?? null, line, ...(waits ? { waits_for: waits } : {}) }));
  const done = t.filter((x) => x.state === "done").length;
  const blocked = t.filter((x) => x.state === "blocked").length;
  const total = t.filter((x) => x.state !== "dropped").length;
  return {
    id, title, status, priority, outcome, tasks: t, path: `.lmbrain-lite/milestones/${id}.md`, created: "2026-09-01", updated: "2026-09-04",
    total, done, blocked, progress: total ? done / total : 0, malformed: false,
  };
};

const milestones: Milestone[] = [
  milestone("M-01", "Project skeleton", "done", 1, "Fastify service boots, CI runs tests, Postgres migrations in place.", [["T-01", "Fastify app + health route", "done"], ["T-02", "Postgres + Kysely setup", "done"], ["T-03", "CI workflow with tests", "done"], ["T-04", "Migration runner", "done"]]),
  milestone("M-02", "Login flow", "active", 2, "Users can sign in, stay signed in, and sign out on every device.", [["T-01", "Login form + validation", "done"], ["T-02", "Password hashing (argon2)", "done"], ["T-03", "Access token issue", "done"], ["T-04", "Session table + repo", "done"], ["T-05", "Refresh endpoint with rotation", "done"], ["T-06", "Deploy to staging", "blocked", "needs ATLAS_STAGING_KEY", ["M-03/T-01"]], ["T-07", "Logout everywhere", "open"], ["T-08", "Rate limit login attempts", "open"], ["T-09", "Support legacy login links", "dropped", "The old links are out of use."]]),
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
  [12, "lead", "M-02/T-09", "task", "dropped: The old links are out of use. — Support legacy login links"],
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
  [3 * DAY + 59, "lead", "M-02/T-09", "task", "added 'Support legacy login links'"],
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


function digest(): ProjectDigest {
  if (emptyPulse()) {
    return {
      project: "Atlas API", kit_version: "0.1.0", profile: "standard", engine: "custom", focus: [], milestones: [], active_milestone: null, active_milestones: [], next_milestone: null, open_tasks: [], blocked_tasks: [], recent_log: [], note: null,
      memory: { total: 0, active: 0, recent: [] }, diagnostics: [], total_tasks: 0, done_tasks: 0, progress: 0, writing_rules: "", kit_feedback_rule: "",
      peering: { mode: "off" },
    };
  }
  const activeList = milestones.filter((m) => m.status === "active");
  const active = activeList[0] ?? null;
  const next = milestones.find((m) => m.status === "approved") ?? milestones.find((m) => m.status === "proposed") ?? null;
  const counted = milestones.filter((m) => m.status !== "dropped");
  const total = counted.reduce((a, m) => a + m.total, 0);
  const done = counted.reduce((a, m) => a + m.done, 0);
  const summary = (m: Milestone) => ({ id: m.id, title: m.title, status: m.status, priority: m.priority, total: m.total, done: m.done, blocked: m.blocked, progress: m.progress });
  const taskRefs = (m: Milestone, state: TaskState) => m.tasks.filter((t) => t.state === state)
    .map((t) => ({ milestone_id: m.id, task_id: t.id, title: t.title, state: t.state, reason: t.reason, waits_for: t.waits_for }));
  return {
    project: "Atlas API",
    kit_version: "0.1.0",
    profile: gamedevMock() ? "gamedev" : "standard",
    engine: "custom",
    focus: [],
    milestones: milestones.map(summary),
    active_milestone: active,
    active_milestones: activeList,
    review_milestones: milestones.filter((m) => m.status === "review"),
    next_milestone: next ? summary(next) : null,
    open_tasks: active ? taskRefs(active, "open") : [],
    blocked_tasks: counted.flatMap((m) => taskRefs(m, "blocked")),
    dropped_tasks: milestones.flatMap((m) => taskRefs(m, "dropped")),
    recent_log: log,
    note: { text: "Deploy to staging needs the ATLAS_STAGING_KEY secret. I cannot run T-06 until it is set.", by: "lead", updated: ago(13) },
    memory: { total: 0, active: 0, recent: [] },
    diagnostics: [
      { schema_version: "1", id: "DIAG-demo", code: "knowledge-stale", severity: "warning", artifact_id: null, path: ".lmbrain-lite/knowledge", message: "A knowledge page is old (demo)", next_action: "Ask the lead to review it.", fixability: "manual" },
      { schema_version: "1", id: "DIAG-demo-2", code: "version-missing", severity: "error", artifact_id: null, path: ".lmbrain-lite/VERSION", message: "The kit VERSION file is missing (demo)", next_action: "Restore the kit VERSION file.", fixability: "manual" },
      { schema_version: "1", id: "DIAG-demo-3", code: "knowledge-stale", severity: "info", artifact_id: null, path: ".lmbrain-lite/knowledge", message: "Two knowledge pages are older than 30 days (demo)", next_action: "Ask the lead to review them.", fixability: "manual" },
    ],
    total_tasks: total,
    done_tasks: done,
    progress: total ? done / total : 0,
    kit_feedback_rule: "When LMBrain Lite itself does not work as its documents say, record it at once with lmbrain_feedback_record.",
    writing_rules: "Talk to the operator in Italian or English. Write all brain text, code, code comments, documentation, commit messages and pull requests in ASD-STE100 Simplified Technical English.",
    peering: peeringDigestFixture(),
  };
}

const minutesAgo = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();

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
      db_modified: minutesAgo(180),
      nodes: state === "ready" || state === "syncing" || state === "failed" ? 48_213 : null,
      edges: state === "ready" || state === "syncing" || state === "failed" ? 131_907 : null,
      files: state === "ready" || state === "syncing" || state === "failed" ? 1_284 : null,
      tree_modified: minutesAgo(20),
    },
    entry: state === "ready" ? "owned" : "absent",
    last_sync: state === "ready" ? minutesAgo(180) : null,
    last_error: state === "failed" ? "tokensave sync exited with Some(1)\nerror: cannot open .tokensave/tokensave.db" : null,
    job_started: state === "indexing" || state === "syncing" ? minutesAgo(2) : null,
  };
}

const roadmap = (): Roadmap => ({ title: "Roadmap", milestones: emptyPulse() ? [] : [...milestones].sort((a, b) => a.priority - b.priority), diagnostics: [] });

const wikiTree: WikiTree = {
  root: {
    name: ".lmbrain-lite", path: ".lmbrain-lite", kind: "folder", count: 12,
    children: [
      { name: "knowledge", path: ".lmbrain-lite/knowledge", kind: "knowledge", count: 4, children: ["architecture", "codebase-map", "glossary", "setup-and-run"].map((n) => ({ name: n, path: `.lmbrain-lite/knowledge/${n}.md`, kind: "file", count: null, children: [] })) },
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
  milestone_count: 4, task_count: 20, active_milestone: "M-02", project_kit_version: kitVersionsFixture().project, bundled_kit_version: kitVersionsFixture().bundled, bundled_kit_path: "kit/.lmbrain-lite", kit_migration_status: kitVersionsFixture().status, standard_project: null,
};
const recent: WorkspaceSummary[] = [
  { path: "C:\\Git\\atlas-api", name: "atlas-api", health: "ok", last_opened: "today 11:52", branch: null, is_clean: null },
  { path: "C:\\Git\\billing-worker", name: "billing-worker", health: "ok", last_opened: "yesterday", branch: null, is_clean: null },
  { path: "C:\\Git\\atlas-web", name: "atlas-web", health: "warn", last_opened: "2 days ago", branch: null, is_clean: null },
  { path: "C:\\Git\\infra", name: "infra-terraform", health: "none", last_opened: "last week", branch: null, is_clean: null },
  { path: "D:\\Projects\\docs-site", name: "docs-site", health: "ok", last_opened: "2 weeks ago", branch: null, is_clean: null },
];

/** `?mock&visual-review`, `?mock&look`, `?mock&scenes`, `?mock&performance` or `?mock&assets` opens a gamedev workspace. */
function gamedevMock(): boolean {
  const query = new URLSearchParams(window.location.search);
  return ["visual-review", "look", "scenes", "performance", "assets"].some((page) => query.has(page));
}

export function installMockIpc() {
  mockWindows("main");
  // The sample mockups come from the Vite dev server, not from the preview protocol.
  window.__LMBRAIN_DESIGN_BASE__ = "/__mock-design/";
  window.__LMBRAIN_LOOK_BASE__ = "/__mock-look/";
  window.__LMBRAIN_ASSET_BASE__ = "/__mock-asset/";
  const visualQuery = new URLSearchParams(window.location.search);
  if (gamedevMock()) {
    workspace.profile = "gamedev";
    workspace.engine = "custom";
  }
  if (visualQuery.has("visual-review")) {
    if (!milestones.some((item) => item.id === "M-07")) {
      milestones.push(milestone("M-07", "Harbor look", "review", 7, "The harbor matches the approved visual target.", [["T-01", "Capture the harbor", "done"], ["T-02", "Review the harbor look", "done"]]));
      // No visual review: its verdict is on the Roadmap (#113).
      milestones.push(milestone("M-08", "Save system", "review", 8, "The player can save and load the harbor.", [["T-01", "Save file format", "done"], ["T-02", "Load at start", "done"]]));
    }
  }
  const visualData = visualReviewFixture(visualQuery.get("visual-review") === "empty");
  const lookData = lookBoardFixture(visualQuery.get("look") === "empty");
  const scenesData = scenesFixture(visualQuery.get("scenes") === "empty");
  let sceneRuns = visualQuery.get("scenes") === "run" ? [sceneRunFixture(1, "Scenes/TestLot", scenesData.scenes[0]?.command ?? "", false)] : [];
  const perfData = perfFixture(visualQuery.get("performance") === "empty");
  const assetData = assetsFixture(visualQuery.get("assets") === "empty");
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
      case "get_code_snapshot": {
        const snapshot = codeSnapshotFixture(typeof a.milestone === "string" ? a.milestone : null);
        if (snapshot?.quality && new URLSearchParams(window.location.search).get("codeAnalysis") === "stale") {
          return { ...snapshot, quality_stale: "The tokensave index is older than the working tree." };
        }
        return snapshot;
      }
      case "get_code_note": return codeNoteFixture(typeof a.milestone === "string" ? a.milestone : null);
      case "open_workspace_file": return null;
      case "open_memory_evidence": return null;
      case "get_insights": return insightsFixture(typeof a.rangeDays === "number" ? a.rangeDays : null);
      case "get_code_index_status": return mockCodeIndexStatus();
      case "get_code_index_settings": case "set_tokensave_bin": return { enabled: true, tokensave_bin: (a.path as string | null) ?? null, disabled_workspaces: [] };
      case "set_code_index_enabled": return { enabled: a.scope === "global" ? Boolean(a.enabled) : true, tokensave_bin: null, disabled_workspaces: [] };
      case "code_index_check_again": return mockCodeIndexStatus().binary;
      case "code_index_sync": case "code_index_rebuild": return null;
      case "get_pulse_data": return digest();
      case "get_roadmap": return roadmap();
      case "get_project_log": return emptyPulse() ? [] : [...log, ...repositoryLogFixture, ...skillsLogFixture];
      case "approve_milestone": { const m = milestones.find((x) => x.id === a.milestoneId); if (m) m.status = "approved"; return m; }
      case "get_visual_reviews": return visualData;
      case "get_look_board": return lookData;
      case "set_look_reference_obsolete": {
        const reference = lookData.references.find((item) => item.file === a.file)!;
        reference.obsolete = a.obsolete ? { reason: String(a.reason), by: "operator", date: new Date().toISOString().slice(0, 10) } : null;
        return reference;
      }
      case "get_scenes": return scenesData;
      case "get_scene_runs": return sceneRuns;
      case "launch_scene": {
        const scene = scenesData.scenes.find((item) => item.name === a.scene);
        if (!scene?.command) throw new Error(`scene ${String(a.scene)} has no launch command in .lmbrain-lite/scenes.md`);
        const open = sceneRuns.filter((run) => run.running);
        if (open.length > 0 && !a.confirmed) return { run: null, warnings: open.map((run) => `${run.scene} is still running from the app (process ${run.pid}).`) };
        const run = sceneRunFixture(sceneRuns.length + 1, scene.name, scene.command, true);
        sceneRuns = [...sceneRuns.filter((item) => item.running || item.scene !== scene.name), run];
        return { run, warnings: [] };
      }
      case "stop_scene_run": {
        sceneRuns = sceneRuns.map((run) => run.id === a.id ? { ...run, running: false, exit_code: null, output: `${run.output}Stopped by the operator.\n` } : run);
        return sceneRuns.find((run) => run.id === a.id);
      }
      case "add_look_annotation": {
        const review = visualData.reviews.find((item) => item.review_id === a.reviewId)!;
        review.annotations.push({ id: `A-${String(review.annotations.length + 1).padStart(2, "0")}`, shot_id: String(a.shotId), x: Number(a.x), y: Number(a.y), note: String(a.note), created: new Date().toISOString(), task_id: null });
        return review;
      }
      case "approve_look": case "request_look_changes": {
        const m = milestones.find((item) => item.id === a.milestoneId)!;
        m.status = cmd === "approve_look" ? "done" : "active";
        if (cmd === "request_look_changes") {
          visualData.reviews.forEach((review) => review.annotations.forEach((annotation) => {
            if (review.milestone_id === m.id && annotation.task_id === null) annotation.task_id = `T-${String(m.total + 1).padStart(2, "0")}`;
          }));
        }
        visualData.milestones = visualData.milestones.map((item) => item.id === m.id ? { ...item, status: m.status } : item);
        if (cmd === "approve_look") visualData.approved[m.id] = { "harbor-front": ".lmbrain-lite/look/approved/M-06/approved.svg" };
        return m;
      }
      case "get_perf_data": return perfData;
      case "get_asset_board": return assetData;
      case "review_asset": {
        const entry = assetData.assets.find((item) => item.id === a.assetId);
        if (!entry || entry.status !== "in-review") throw new Error(`asset ${String(a.assetId)} is not in review`);
        if (!a.approve && !String(a.note ?? "").trim()) throw new Error("a rejection needs a note");
        entry.status = a.approve ? "approved" : "rejected";
        entry.note = String(a.note ?? "").trim() || entry.note;
        entry.by = "operator";
        entry.updated = new Date().toISOString();
        return entry;
      }
      case "request_milestone_changes": {
        const m = milestones.find((item) => item.id === a.milestoneId)!;
        m.status = "active";
        return m;
      }
      case "reorder_milestones": { (a.milestoneIds as string[]).forEach((id, i) => { const m = milestones.find((x) => x.id === id); if (m) m.priority = i + 1; }); return milestones.map((m) => ({ id: m.id, title: m.title, status: m.status, priority: m.priority, total: m.total, done: m.done, blocked: m.blocked, progress: m.progress })); }
      case "get_workspace_snapshot": {
        const snapshot: WorkspaceSnapshot = {
          pulse: digest(), roadmap: roadmap(), dreams: dreamsFixture(), memories: memoriesFixture(), diagnostics: digest().diagnostics,
          skills: skillsFixture(),
          statistics: { milestones_total: 4, milestones_by_status: [], tasks_total: 20, tasks_done: 9, tasks_blocked: 1, tasks_by_state: [], progress: 0.45, log_entries: 8, dreams: 0, memories: 0, skills: 1, diagnostics_total: 1, diagnostics_by_severity: [] },
        };
        return snapshot;
      }
      case "get_kit_feedback": return feedbackFixture();
      case "get_dreams": return dreamsFixture();
      case "get_wiki_tree": return emptyWikiTree() ? { root: { ...wikiTree.root, children: [], count: 0 } } : wikiTree;
      case "get_wiki_overview": return wikiOverviewFixture();
      case "get_wikilink_index": return wikilinkIndex;
      case "get_wiki_page": return wikiPageFixture(String(a.path));
      case "search_content": return [{ path: "knowledge/architecture.md", snippet: "Atlas API is a single Fastify service…" }];
      case "get_harness_approval_status": return harnessApprovalFixture();
      case "plan_harness_configuration": return harnessPlanFixture();
      case "get_git_version": return new URLSearchParams(window.location.search).get("git") === "missing" ? null : "2.47.1.windows.1";
      case "get_harness_drift": return harnessDriftFixture();
      case "mcp_tool_catalog": return mcpCatalogFixture();
      case "mcp_manual_setup": return '[mcp_servers.lmbrain-lite]\ncommand = "lmbrain-lite-mcp"\nargs = ["--root", "C:/Git/atlas-api"]\n';
      case "mcp_other_servers": return mcpServersFixture();
      case "mcp_status": return mcpStatusFixture();
      case "get_design_mockups": {
        const design = new URLSearchParams(window.location.search).get("design");
        if (design === "error") throw new Error("The design directory could not be read.");
        return design === "empty" ? [] : designMockupsFixture();
      }
      case "get_design_mockup_details": return designDetailsFixture(String(a.path));
      case "get_git_details": return gitDetailsFixture();
      case "get_git_worktrees": return gitWorktreesFixture();
      case "get_github_pat_configured": return githubTokenFixture();
      case "get_github_dashboard": return githubDashboardFixture();
      case "get_git_file_diff": return gitFileDiffFixture(String(a.path));
      case "get_claude_eli5_preference": return { enabled: false };
      case "set_claude_eli5_preference": return { enabled: Boolean(a.enabled) };
      case "get_graphics_settings": {
        const reduced = localStorage.getItem("lmbrain-lite.gpu") === "low";
        return { reduce_gpu: reduced, web_view_supported: true, restart_required: reduced };
      }
      case "set_reduce_gpu": return { reduce_gpu: Boolean(a.enabled), web_view_supported: true, restart_required: Boolean(a.enabled) };
      case "restart_app": return null;
      case "get_peering_status": case "refresh_origin_now": case "cancel_peer_pairing": return peeringStatusFixture();
      case "get_peering_digest": return peeringDigestFixture();
      case "update_peering_settings": {
        const status = peeringStatusFixture();
        return { ...status, settings: { ...status.settings, ...(a.patch as object) } };
      }
      case "start_peer_pairing": return { ...peeringStatusFixture(), pairing: { machine: String(a.machine), check: "482 913" } };
      case "accept_peer_request": case "decline_peer_request": return peeringStatusFixture();
      case "confirm_peer_pairing": {
        if (String(a.pin) !== "123456") throw new Error("The PIN is not correct.");
        return peeringStatusFixture();
      }
      case "remove_peer_pairing": return peeringStatusFixture();
      case "probe_harnesses": return visualHarnesses;
      case "update_harness": {
        const host = (a.request as { host: string }).host;
        const status = visualHarnesses.find((item) => item.host === host)!;
        await new Promise((resolve) => setTimeout(resolve, 1500));
        return harnessUpdateFixture(status as Parameters<typeof harnessUpdateFixture>[0]);
      }
      case "get_kit_changelog": return kitChangelogFixture();
      case "check_for_update": return updateStatusFixture();
      case "get_update_settings": return { check_on_launch: true, last_checked: null };
      case "set_update_check_on_launch": return { check_on_launch: Boolean(a.enabled), last_checked: null };
      case "install_update": await new Promise((resolve) => setTimeout(resolve, 3000)); throw new Error("The mock does not install updates.");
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
