// Dev-only data for the launch screen (#38): one card for each state of the page.
import type { LogEntry, Milestone, WorkspaceCard, WorkspaceSummary } from "../types";
import { codeHistoryFixture } from "./codeAnalysisFixture";

const pad = (value: number) => String(value).padStart(2, "0");

/** A log timestamp `minutes` before now, in the local format of `LOG.md`. */
function ago(minutes: number): string {
  const at = new Date(Date.now() - minutes * 60_000);
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}T${pad(at.getHours())}:${pad(at.getMinutes())}`;
}

const entry = (minutes: number, by: string, target: string | null, kind: string, message: string): LogEntry => ({ timestamp: ago(minutes), by, target, kind, message });

function milestone(id: string, title: string, tasks: Array<[string, string, "open" | "done" | "blocked"]>): Milestone {
  const list = tasks.map(([tid, tt, state], line) => ({ id: tid, title: tt, state, reason: state === "blocked" ? "needs a secret" : null, line }));
  const done = list.filter((t) => t.state === "done").length;
  const blocked = list.filter((t) => t.state === "blocked").length;
  return {
    id, title, status: "active", priority: 1, outcome: "", tasks: list, path: `.lmbrain-lite/milestones/${id}.md`, created: "2026-09-01", updated: "2026-09-04",
    total: list.length, done, blocked, progress: list.length ? done / list.length : 0, malformed: false,
  };
}

const empty: Omit<WorkspaceCard, "path"> = {
  exists: true, has_kit: true, branch: "main", is_clean: true, active_milestone: null, activity: Array(14).fill(0), recent_log: [], diagnostics: [], code: null, code_lines_added: null, profile: "standard", engine: null,
};

function codeHead() {
  const heads = codeHistoryFixture();
  const last = heads[heads.length - 1] ?? null;
  const before = heads[heads.length - 2];
  return { code: last, code_lines_added: last ? last.totals.prod_code - (before?.totals.prod_code ?? 0) : null };
}

const CARDS: Record<string, Omit<WorkspaceCard, "path">> = {
  "atlas-api": {
    ...empty, branch: "feat/login", is_clean: false,
    active_milestone: milestone("M-02", "Login flow", [["T-01", "Login form + validation", "done"], ["T-02", "Password hashing (argon2)", "done"], ["T-03", "Access token issue", "done"], ["T-04", "Session table + repo", "done"], ["T-05", "Refresh endpoint with rotation", "done"], ["T-06", "Deploy to staging", "blocked"], ["T-07", "Logout everywhere", "open"], ["T-08", "Rate limit login attempts", "open"]]),
    activity: [2, 0, 4, 6, 3, 0, 0, 5, 9, 7, 4, 8, 11, 6],
    recent_log: [
      entry(118, "lead", "M-02/T-06", "task", "blocked: needs ATLAS_STAGING_KEY — Deploy to staging"),
      entry(130, "lead", "M-02", "test", "refresh endpoint + tests, 6 passing"),
      entry(131, "lead", "M-02/T-05", "task", "done — Refresh endpoint with rotation"),
      entry(170, "sub:tests", "M-02", "test", "vitest 41 passed, 0 failed"),
      entry(260, "operator", "M-03", "status", "proposed -> approved"),
    ],
    ...codeHead(),
  },
  // A kit with no active milestone and an empty log.
  "billing-worker": { ...empty, branch: "main", is_clean: true },
  "atlas-web": {
    ...empty, branch: "release/2.1", is_clean: true, profile: "gamedev", engine: "unreal",
    active_milestone: milestone("M-07", "Checkout redesign", [["T-01", "Cart drawer", "done"], ["T-02", "Address form", "open"], ["T-03", "Payment step", "open"], ["T-04", "Order summary", "open"]]),
    activity: [3, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    recent_log: [entry(60 * 24 * 12, "lead", "M-07/T-01", "task", "done — Cart drawer")],
    diagnostics: [
      { schema_version: "1", id: "DIAG-1", code: "milestone-multiple-active", severity: "warning", artifact_id: null, path: ".lmbrain-lite/milestones", message: "Two milestones are active", next_action: "Keep one milestone active.", fixability: "governed-mutation" },
      { schema_version: "1", id: "DIAG-2", code: "version-missing", severity: "error", artifact_id: null, path: ".lmbrain-lite/VERSION", message: "The kit VERSION file is missing", next_action: "Restore the kit VERSION file.", fixability: "manual" },
    ],
  },
  "infra-terraform": { ...empty, has_kit: false, branch: "main", is_clean: false, activity: Array(14).fill(0) },
  "docs-site": { ...empty, exists: false, has_kit: false, branch: null, is_clean: null },
};

/** `?mock&picker=empty` shows the first run. */
export function recentWorkspacesFixture(recent: WorkspaceSummary[]): WorkspaceSummary[] {
  return new URLSearchParams(window.location.search).get("picker") === "empty" ? [] : recent;
}

/** `?mock&picker=slow` keeps the cards loading for two seconds, to show the skeletons. */
export async function workspaceCardFixture(path: string, recent: WorkspaceSummary[]): Promise<WorkspaceCard> {
  if (new URLSearchParams(window.location.search).get("picker") === "slow") {
    await new Promise((resolve) => setTimeout(resolve, 2000));
  }
  const name = recent.find((item) => item.path === path)?.name ?? "";
  return { path, ...(CARDS[name] ?? empty) };
}
