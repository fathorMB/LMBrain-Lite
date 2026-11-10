// Sample data for the Repository page in `?mock`.
// `?mock&repo=clean`: no change, in sync, no worktree.
// `?mock&repo=notoken`: no GitHub token, thus no reviews and no checks.
// `?mock&repo=nogithub`: the origin remote is not on GitHub.
// `?mock&repo=empty`: a new repository: no commit, no upstream, no remote.
// `?mock&repo=error`: the git details cannot be read.
import type { GitCommit, GitDetails, GitFile, GitHubDashboard, GitHubWorkflowRun, GitWorktree, LogEntry } from "../types";

type RepoMode = "live" | "clean" | "notoken" | "nogithub" | "empty" | "error";

function mode(): RepoMode {
  const value = new URLSearchParams(window.location.search).get("repo");
  return value === "clean" || value === "notoken" || value === "nogithub" || value === "empty" || value === "error" ? value : "live";
}

const minutes = (count: number) => new Date(Date.now() - count * 60_000).toISOString();

const file = (path: string, status: GitFile["status"], diff_target: GitFile["diff_target"], additions: number | null, deletions: number | null, original_path: string | null = null): GitFile => ({ path, status, diff_target, original_path, additions, deletions });

const FILES: GitFile[] = [
  file("src/components/Repository/RepositoryView.tsx", "unstaged", "unstaged", 214, 96),
  file("src/components/Repository/model.ts", "untracked", "untracked", 142, 0),
  file("src/components/Repository/GitHubSection.tsx", "deleted", "staged", 0, 269),
  file("src/lib/commands.ts", "staged", "staged", 6, 1),
  file("src/lib/gitDiff.ts", "renamed", "staged", 4, 2, "src/lib/diff.ts"),
  file("src-tauri/src/commands/git_details.rs", "unstaged", "unstaged", 188, 12),
  file("public/logo.png", "unstaged", "unstaged", null, null),
  file("README.md", "conflicted", "conflicted", 3, 3),
];

const commit = (hash: string, subject: string, author: string, ageMinutes: number, tags: string[] = []): GitCommit => ({ hash, short_hash: hash.slice(0, 7), subject, author, date: minutes(ageMinutes), tags });

const COMMITS: GitCommit[] = [
  commit("9b45630e1f2a3b4c5d6e7f8091a2b3c4d5e6f708", "feat(ui): MCP as a live map of the hosts, a tool catalog and the harness steps (#47)", "Moreno Bruschi", 35),
  commit("31f4bc0a9b8c7d6e5f4a3b2c1d0e9f8a7b6c5d4e", "test(ui): make the Insights and Wiki tests independent of the clock", "Moreno Bruschi", 70),
  commit("1abf640b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f", "feat(ui): Design as a live gallery with device frames and Compare (#46)", "Moreno Bruschi", 95),
  commit("1c50ccf3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f809", "feat(ui): Kit Feedback as a severity × category matrix and readable notes (#45)", "Moreno Bruschi", 60 * 5),
  commit("3f0cc19e5f6a7b8c9d0e1f2a3b4c5d6e7f8091a2", "feat(kit): remind the lead to record each problem of LMBrain Lite (#45)", "Moreno Bruschi", 60 * 6),
  commit("ee1bc38f6a7b8c9d0e1f2a3b4c5d6e7f8091a2b3", "feat(ui): Dream Journal as a triage board with confidence and links to code (#44)", "Moreno Bruschi", 60 * 26),
  commit("02a4d6f7b8c9d0e1f2a3b4c5d6e7f8091a2b3c4d", "feat(ui): Insights as process analytics (#43)", "Moreno Bruschi", 60 * 30, ["v0.9.0"]),
  commit("06c86af8c9d0e1f2a3b4c5d6e7f8091a2b3c4d5e", "feat(ui): Project Memory as repository cards with encounters and evidence (#42)", "Moreno Bruschi", 60 * 50),
  commit("6773468d9e0f1a2b3c4d5e6f708192a3b4c5d6e7", "feat(ui): Wiki with a landing page, an outline and link previews (#41)", "Moreno Bruschi", 60 * 74, ["rc-wiki"]),
  commit("e8f7081e0f1a2b3c4d5e6f708192a3b4c5d6e7f8", "feat(ui): Roadmap with a journey lane and drag and drop (#40)", "Moreno Bruschi", 60 * 24 * 4),
  commit("07c80abf1a2b3c4d5e6f708192a3b4c5d6e7f809", "feat(ui): Pulse as a live overview (#39)", "Moreno Bruschi", 60 * 24 * 6, ["v0.8.2"]),
];

/** The `commit` lines of the kit log that tag commits with milestones. */
export const repositoryLogFixture: LogEntry[] = [
  { timestamp: "2026-11-09T23:40", by: "lead", target: "M-07", kind: "commit", message: "Made commit 9b45630 on release/1.0.0 for M-07." },
  { timestamp: "2026-11-09T21:10", by: "lead", target: "M-06/T-04", kind: "commit", message: "Made commit 1abf640 on release/1.0.0." },
  { timestamp: "2026-11-08T20:00", by: "lead", target: "M-05", kind: "commit", message: "Made commit 02a4d6f on release/1.0.0, the close of M-05." },
];

export function gitDetailsFixture(): GitDetails {
  const current = mode();
  if (current === "error") throw new Error("fatal: not a git repository (or any of the parent directories): .git");
  if (current === "empty") {
    return { branch: "main", current_commit: "unknown", ahead: 0, behind: 0, remote_url: null, owner: null, repo: null, files: [file("README.md", "untracked", "untracked", 12, 0)], head_subject: null, upstream: null, recent_commits: [] };
  }
  const github = current !== "nogithub";
  return {
    branch: "release/1.0.0",
    current_commit: "9b45630",
    ahead: current === "clean" ? 0 : 3,
    behind: current === "clean" ? 0 : 1,
    remote_url: github ? "https://github.com/fathorMB/LMBrain-Lite.git" : "git@gitlab.example.com:team/atlas-api.git",
    owner: github ? "fathorMB" : null,
    repo: github ? "LMBrain-Lite" : null,
    files: current === "clean" ? [] : FILES,
    head_subject: COMMITS[0]!.subject,
    upstream: "origin/release/1.0.0",
    recent_commits: COMMITS,
  };
}

const details = (files: GitFile[], branch: string): GitDetails => ({ ...gitDetailsFixture(), branch, files, ahead: 1, behind: 0 });

export function gitWorktreesFixture(): GitWorktree[] {
  if (mode() !== "live") return [];
  return [
    { name: "atlas-m07-t02", path: "C:\\Git\\atlas-m07-t02", branch: "agent/m-07-t-02-refresh-tokens", head: "4be1c0a", prunable: false, locked: false, details: details([file("src/auth/refresh.ts", "unstaged", "unstaged", 48, 9), file("src/auth/refresh.test.ts", "untracked", "untracked", 61, 0)], "agent/m-07-t-02-refresh-tokens") },
    { name: "atlas-m07-t05", path: "C:\\Git\\atlas-m07-t05", branch: "agent/m-07-t-05-docs", head: "77d0e1f", prunable: false, locked: false, details: details([], "agent/m-07-t-05-docs") },
    { name: "atlas-old", path: "C:\\Git\\atlas-old", branch: "agent/m-03-t-01", head: "0c9a4e7", prunable: true, locked: false, details: null },
  ];
}

export function githubTokenFixture(): boolean {
  return mode() !== "notoken";
}

const run = (id: number, name: string, branch: string, status: string, conclusion: string | null, ageMinutes: number): GitHubWorkflowRun => ({
  id,
  name,
  display_title: `${name} on ${branch}`,
  head_branch: branch,
  head_sha: `${id}abcdef0123456789`,
  status,
  conclusion,
  event: "push",
  run_number: id % 1000,
  run_attempt: 1,
  actor: "fathorMB",
  html_url: `https://github.com/fathorMB/LMBrain-Lite/actions/runs/${id}`,
  created_at: minutes(ageMinutes),
  updated_at: minutes(Math.max(0, ageMinutes - 4)),
  run_started_at: minutes(ageMinutes),
});

export function githubDashboardFixture(): GitHubDashboard {
  const token = githubTokenFixture();
  const pr = (number: number, title: string, branch: string, draft: boolean, review: GitHubDashboard["pull_requests"][number]["review_state"], checks: GitHubDashboard["pull_requests"][number]["checks"], ageMinutes: number) => ({
    number,
    title,
    html_url: `https://github.com/fathorMB/LMBrain-Lite/pull/${number}`,
    state: "open",
    user: number === 61 ? "dependabot" : "fathorMB",
    draft,
    created_at: minutes(ageMinutes + 600),
    updated_at: minutes(ageMinutes),
    head_branch: branch,
    head_sha: `${number}0abcdef`,
    review_state: token ? review : null,
    checks: token ? checks : null,
  });
  return {
    has_token: token,
    pull_requests: [
      pr(64, "Release 1.0.0: the page reviews of the milestone", "release/1.0.0", false, "review_required", { passed: 3, failed: 0, pending: 2, skipped: 0 }, 20),
      pr(63, "fix(mcp): keep the presence file when the host restarts", "fix/presence", false, "approved", { passed: 5, failed: 0, pending: 0, skipped: 1 }, 180),
      pr(62, "feat(kit): a migration for the code analysis", "feat/code-migration", false, "changes_requested", { passed: 2, failed: 2, pending: 0, skipped: 0 }, 60 * 26),
      pr(61, "chore(deps): bump vite from 7.1.2 to 7.1.5", "dependabot/npm/vite-7.1.5", true, "commented", { passed: 0, failed: 0, pending: 0, skipped: 0 }, 60 * 50),
    ],
    workflow_runs: [
      run(9101, "CI", "release/1.0.0", "in_progress", null, 3),
      run(9100, "Release build", "release/1.0.0", "queued", null, 4),
      run(9099, "CI", "fix/presence", "completed", "success", 170),
      run(9098, "CI", "feat/code-migration", "completed", "failure", 60 * 25),
      run(9097, "Nightly audit", "main", "completed", "skipped", 60 * 30),
      run(9096, "CI", "main", "completed", "success", 60 * 34),
      run(9095, "CI", "main", "completed", "cancelled", 60 * 40),
      run(9094, "Release build", "main", "completed", "timed_out", 60 * 60),
    ],
  };
}

export function gitFileDiffFixture(path: string) {
  if (path.endsWith(".png")) return { path, diff: "", binary: true, truncated: false };
  return {
    path,
    binary: false,
    truncated: false,
    diff: [
      `diff --git a/${path} b/${path}`,
      `--- a/${path}`,
      `+++ b/${path}`,
      "@@ -12,7 +12,9 @@ export function RepositoryView() {",
      "   const { navigateTo } = useWorkspace();",
      "-  const [gitDetails, setGitDetails] = useState<GitDetails | null>(null);",
      "+  const [local, setLocal] = useState<LocalData | null>(null);",
      "+  const [remote, setRemote] = useState<RemoteData | null>(null);",
      "+  const [log, setLog] = useState<LogEntry[]>([]);",
      "   const [loading, setLoading] = useState(true);",
      "   const [error, setError] = useState<string | null>(null);",
      "",
    ].join("\n"),
  };
}
