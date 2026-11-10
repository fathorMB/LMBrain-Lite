import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { RepositoryView } from "../components/Repository/RepositoryView";
import { barShare, changeKind, checksVerdict, githubErrorText, groupByFolder, isReleaseTag, milestoneTags, runTone, syncState } from "../components/Repository/model";
import { takeRoadmapTarget } from "../components/Roadmap/target";
import * as commands from "../lib/commands";
import type { GitCommit, GitDetails, GitFile, GitHubDashboard, GitHubWorkflowRun, LogEntry } from "../types";

const navigateTo = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../hooks/useWorkspace", () => ({ useWorkspace: () => ({ navigateTo }) }));

const file = (path: string, status: GitFile["status"], diff_target: GitFile["diff_target"], additions: number | null = 1, deletions: number | null = 0): GitFile => ({ path, status, diff_target, original_path: null, additions, deletions });

const commit = (hash: string, subject: string, tags: string[] = []): GitCommit => ({ hash, short_hash: hash.slice(0, 7), subject, author: "Ada", date: "2026-11-09T10:00:00+01:00", tags });

const COMMITS = [commit("a1b2c3d4e5f6a7b8c9d0", "feat: the newest change"), commit("b2c3d4e5f6a7b8c9d0e1", "chore: release", ["v1.0.0"]), commit("c3d4e5f6a7b8c9d0e1f2", "fix: an older change")];

const mockGitDetails: GitDetails = {
  branch: "main",
  current_commit: "a1b2c3d",
  ahead: 1,
  behind: 2,
  remote_url: "https://github.com/fathorMB/LMBrain.git",
  owner: "fathorMB",
  repo: "LMBrain",
  files: [file("src/App.tsx", "unstaged", "unstaged", 12, 4), file("src/index.css", "staged", "staged", 3, 0), file("logo.png", "unstaged", "unstaged", null, null)],
  head_subject: "feat: the newest change",
  upstream: "origin/main",
  recent_commits: COMMITS,
};

const LOG: LogEntry[] = [
  { timestamp: "2026-11-09T10:00", by: "lead", target: "M-03", kind: "commit", message: "Made commit a1b2c3d on main." },
  { timestamp: "2026-11-09T09:00", by: "lead", target: "M-02/T-01", kind: "commit", message: "Made commit c3d4e5f6 on main." },
  { timestamp: "2026-11-09T08:00", by: "lead", target: "M-04", kind: "note", message: "Looked at b2c3d4e." },
];

const run = (id: number, name: string, branch: string, status: string, conclusion: string | null, actor: string | null = "fathorMB", started: string | null = "2026-07-17T10:00:30Z"): GitHubWorkflowRun => ({
  id,
  name,
  display_title: name,
  head_branch: branch,
  head_sha: "a1b2c3d4e5f6a7b8",
  status,
  conclusion,
  event: "push",
  run_number: id % 100,
  run_attempt: 1,
  actor,
  html_url: `https://github.com/fathorMB/LMBrain/actions/runs/${id}`,
  created_at: "2026-07-17T10:00:00Z",
  updated_at: "2026-07-17T10:05:00Z",
  run_started_at: started,
});

const mockGitHubDashboard: GitHubDashboard = {
  has_token: true,
  pull_requests: [
    {
      number: 12,
      title: "Fix sidebar layout",
      html_url: "https://github.com/fathorMB/LMBrain/pull/12",
      state: "open",
      user: "fathorMB",
      draft: false,
      created_at: "2026-07-16T12:00:00Z",
      updated_at: "2026-07-16T12:00:00Z",
      head_branch: "fix/sidebar",
      head_sha: "abc",
      review_state: "changes_requested",
      checks: { passed: 2, failed: 1, pending: 0, skipped: 0 },
    },
  ],
  workflow_runs: [run(999, "CI Build", "main", "completed", "success"), run(998, "Nightly Audit", "main", "completed", "skipped", null, null), run(997, "Deploy", "release/next", "in_progress", null), run(996, "CI Build", "feature/x", "completed", "failure")],
};

vi.mock("../lib/commands", () => ({
  getGitDetails: vi.fn(),
  getGitWorktrees: vi.fn(),
  createGitWorktree: vi.fn(async () => ({})),
  removeGitWorktree: vi.fn(async () => []),
  pruneGitWorktrees: vi.fn(async () => []),
  getGitFileDiff: vi.fn(),
  getGitHubPatConfigured: vi.fn(),
  getGitHubDashboard: vi.fn(),
  saveGitHubPat: vi.fn(async () => {}),
  deleteGitHubPat: vi.fn(async () => {}),
  getProjectLog: vi.fn(),
}));

describe("Repository (#48)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    takeRoadmapTarget();
    vi.mocked(commands.getGitDetails).mockResolvedValue(mockGitDetails);
    vi.mocked(commands.getGitWorktrees).mockResolvedValue([]);
    vi.mocked(commands.getGitFileDiff).mockResolvedValue({ path: "src/App.tsx", diff: "", binary: false, truncated: false });
    vi.mocked(commands.getGitHubPatConfigured).mockResolvedValue(true);
    vi.mocked(commands.getGitHubDashboard).mockResolvedValue(mockGitHubDashboard);
    vi.mocked(commands.getProjectLog).mockResolvedValue(LOG);
  });

  it("shows the branch, the HEAD commit, the upstream and the ahead and behind counts", async () => {
    render(<RepositoryView />);
    const hero = await screen.findByRole("region", { name: /^Branch main at a1b2c3d/ });
    expect(hero.getAttribute("aria-label")).toContain("Ahead and behind the upstream origin/main: 1 ahead, 2 behind. 3 changed files.");
    expect(within(hero).getByRole("heading", { name: "main" })).toBeDefined();
    expect(within(hero).getByText("feat: the newest change")).toBeDefined();
    expect(within(hero).getByRole("status").textContent).toContain("3 changed");
  });

  it("groups the changed files by folder with line counts", async () => {
    render(<RepositoryView />);
    const src = await screen.findByRole("region", { name: "src: 2 files, +15 −4" });
    expect(within(src).getByText("App.tsx")).toBeDefined();
    expect(within(src).getByText("+12 −4")).toBeDefined();
    const root = screen.getByRole("region", { name: "Repository root: 1 files, +0 −0" });
    expect(within(root).getAllByText("binary").length).toBe(2);
  });

  it("opens the selected file in the diff viewer", async () => {
    vi.mocked(commands.getGitFileDiff).mockResolvedValueOnce({ path: "src/App.tsx", diff: "@@ -1 +1 @@\n-old\n+new", binary: false, truncated: false });
    render(<RepositoryView />);
    fireEvent.click(await screen.findByRole("button", { name: "View diff for src/App.tsx, status unstaged, unstaged, +12 −4" }));
    await waitFor(() => expect(screen.getByRole("dialog", { name: /src\/App\.tsx/ })).toBeDefined());
    expect(commands.getGitFileDiff).toHaveBeenCalledWith("src/App.tsx", "unstaged", undefined);
  });

  it("says so when the tree is clean", async () => {
    vi.mocked(commands.getGitDetails).mockResolvedValue({ ...mockGitDetails, files: [] });
    render(<RepositoryView />);
    expect(await screen.findByText("Working directory clean")).toBeDefined();
    expect(screen.getByRole("status").textContent).toContain("Clean");
  });

  it("shows the recent commits with release tags and milestone tags from the kit log", async () => {
    render(<RepositoryView />);
    const list = await screen.findByRole("list", { name: "3 recent commits" });
    const items = within(list).getAllByRole("listitem");
    expect(items[0]!.className).toContain("is-head");
    expect(items[1]!.className).toContain("is-release");
    expect(within(items[1]!).getByText("v1.0.0")).toBeDefined();
    await waitFor(() => expect(within(items[0]!).getByRole("button", { name: "Open M-03 on the Roadmap" })).toBeDefined());
    expect(within(items[2]!).getByRole("button", { name: "Open M-02 on the Roadmap" })).toBeDefined();
    expect(within(items[1]!).queryByRole("button")).toBeNull();
    fireEvent.click(within(items[0]!).getByRole("button", { name: "Open M-03 on the Roadmap" }));
    expect(takeRoadmapTarget()).toEqual({ milestone: "M-03", task: null });
    expect(navigateTo).toHaveBeenCalledWith("roadmap");
  });

  it("shows the worktrees as cards and scopes the changes to one", async () => {
    vi.mocked(commands.getGitWorktrees).mockResolvedValue([
      { name: "agent-fix-97", path: "C:/temp/worktrees/agent-fix-97", branch: "agent/fix-97", head: "f00ba12", prunable: false, locked: false, details: { ...mockGitDetails, branch: "agent/fix-97", files: [file("src/worktree-only.ts", "unstaged", "unstaged")] } },
      { name: "agent-clean", path: "C:/temp/worktrees/agent-clean", branch: "agent/clean", head: "c1ea400", prunable: false, locked: false, details: { ...mockGitDetails, files: [] } },
      { name: "agent-stale", path: "C:/temp/worktrees/agent-stale", branch: "agent/stale", head: "dead123", prunable: true, locked: false, details: null },
    ]);
    render(<RepositoryView />);

    await screen.findByText("Worktrees · 3");
    expect(screen.getByRole("article", { name: "Worktree agent/fix-97, dirty" })).toBeDefined();
    expect(within(screen.getByRole("article", { name: "Worktree agent/clean, clean" })).getByText("removable")).toBeDefined();
    expect(screen.getByRole("article", { name: "Worktree agent/stale, prunable" })).toBeDefined();

    // #18: create, remove and prune go through the backend by name; prune is
    // offered only because git reports something prunable.
    fireEvent.change(screen.getByLabelText("New worktree branch"), { target: { value: "agent/m-01-t-02-api" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() => expect(commands.createGitWorktree).toHaveBeenCalledWith("agent/m-01-t-02-api"));
    fireEvent.click(screen.getByRole("button", { name: "Remove worktree agent-fix-97" }));
    await waitFor(() => expect(commands.removeGitWorktree).toHaveBeenCalledWith("agent-fix-97"));
    expect(screen.queryByRole("button", { name: "Remove worktree agent-stale" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Prune" }));
    await waitFor(() => expect(commands.pruneGitWorktrees).toHaveBeenCalled());

    // The prunable worktree is not a scope.
    const scope = screen.getByRole("group", { name: "Tree" });
    expect(within(scope).queryByRole("button", { name: /agent\/stale/ })).toBeNull();
    fireEvent.click(within(scope).getByRole("button", { name: /agent\/fix-97/ }));
    await waitFor(() => expect(screen.getByText("worktree-only.ts")).toBeDefined());
    expect(screen.queryByText("App.tsx")).toBeNull();

    // Diffs for worktree files are requested against the worktree scope.
    fireEvent.click(screen.getByRole("button", { name: /^View diff for src\/worktree-only\.ts/ }));
    await waitFor(() => expect(commands.getGitFileDiff).toHaveBeenCalledWith("src/worktree-only.ts", "unstaged", "agent-fix-97"));
  });

  it("shows the pull requests with the review state and the checks", async () => {
    render(<RepositoryView />);
    const pr = await screen.findByRole("article", { name: "Pull request #12: Fix sidebar layout" });
    expect(pr.className).toContain("lt-repo-pr--failing");
    expect(within(pr).getByText("Changes requested")).toBeDefined();
    expect(within(pr).getByRole("img", { name: "Checks failing for #12: passed 2, failed 1" })).toBeDefined();
    expect(within(pr).getByRole("link").getAttribute("href")).toBe("https://github.com/fathorMB/LMBrain/pull/12");
  });

  it("shows the runs of every outcome as a lane, with a running indicator", async () => {
    render(<RepositoryView />);
    const strip = await screen.findByRole("img", { name: /^Last 4 runs/ });
    expect(strip.getAttribute("aria-label")).toBe("Last 4 runs, newest first: 1 succeeded, 1 failed, 1 running, 1 other");
    expect(screen.getByText("Success")).toBeDefined();
    expect(screen.getByText("Skipped")).toBeDefined();
    expect(screen.getByText("In progress")).toBeDefined();
    expect(screen.getByText("Failure")).toBeDefined();
    expect(screen.getByRole("button", { name: "View details for run Deploy, In progress, branch release/next" }).className).toContain("lt-repo-run--running");
  });

  it("opens the workflow run details modal with metadata and GitHub link", async () => {
    render(<RepositoryView />);
    fireEvent.click(await screen.findByRole("button", { name: "View details for run CI Build, Success, branch main" }));
    expect(await screen.findByRole("dialog", { name: /CI Build/ })).toBeDefined();
    expect(screen.getByText("a1b2c3d4e5f6")).toBeDefined();
    expect(screen.getByRole("link", { name: /open on github/i }).getAttribute("href")).toBe("https://github.com/fathorMB/LMBrain/actions/runs/999");
  });

  it("renders missing run metadata as placeholders and closes the modal with Escape", async () => {
    render(<RepositoryView />);
    fireEvent.click(await screen.findByRole("button", { name: "View details for run Nightly Audit, Skipped, branch main" }));
    await screen.findByRole("dialog", { name: /Nightly Audit/ });
    expect(screen.getAllByText("—").length).toBeGreaterThanOrEqual(2);
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Nightly Audit/ })).toBeNull());
  });

  it("explains the token in one compact card and saves a token", async () => {
    vi.mocked(commands.getGitHubPatConfigured).mockResolvedValueOnce(false).mockResolvedValue(true);
    render(<RepositoryView />);
    fireEvent.click(await screen.findByRole("button", { name: "Set up a token" }));
    fireEvent.change(screen.getByLabelText("GitHub token"), { target: { value: "secret-token" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(commands.saveGitHubPat).toHaveBeenCalledWith("secret-token"));
    expect(await screen.findByRole("button", { name: "Delete token" })).toBeDefined();
  });

  it("deletes a configured GitHub token after confirmation", async () => {
    const confirmSpy = vi.spyOn(window, "confirm").mockReturnValue(true);
    render(<RepositoryView />);
    fireEvent.click(await screen.findByRole("button", { name: "Delete token" }));
    await waitFor(() => expect(commands.deleteGitHubPat).toHaveBeenCalledOnce());
    confirmSpy.mockRestore();
  });

  it("explains a private repository that GitHub hides without a token", async () => {
    vi.mocked(commands.getGitHubPatConfigured).mockResolvedValue(false);
    vi.mocked(commands.getGitHubDashboard).mockRejectedValue("GitHub API Pulls request failed with status 404: {\"message\":\"Not Found\"}");
    render(<RepositoryView />);
    const alert = await screen.findByText(/without a token/);
    expect(alert.textContent).toContain("fathorMB/LMBrain");
    expect(alert.textContent).not.toContain("{");
  });

  it("explains a remote that is not on GitHub", async () => {
    vi.mocked(commands.getGitDetails).mockResolvedValue({ ...mockGitDetails, owner: null, repo: null, remote_url: "git@gitlab.example.com:a/b.git" });
    render(<RepositoryView />);
    expect(await screen.findByText("No GitHub remote")).toBeDefined();
    expect(commands.getGitHubDashboard).not.toHaveBeenCalled();
  });

  it("refreshes repository data on demand", async () => {
    render(<RepositoryView />);
    await screen.findByRole("heading", { name: "main" });
    vi.mocked(commands.getGitDetails).mockResolvedValueOnce({ ...mockGitDetails, branch: "release/3.0.1", current_commit: "d4e5f6a" });
    fireEvent.click(screen.getByRole("button", { name: /refresh/i }));
    expect(await screen.findByRole("heading", { name: "release/3.0.1" })).toBeDefined();
  });

  it("shows an actionable initial-load error", async () => {
    vi.mocked(commands.getGitDetails).mockRejectedValueOnce(new Error("repository unavailable"));
    render(<RepositoryView />);
    expect(await screen.findByText("repository unavailable")).toBeDefined();
  });
});

describe("Repository model", () => {
  it("names the kind of each change", () => {
    expect(["untracked", "deleted", "renamed", "conflicted", "staged", "unstaged"].map((status) => changeKind(file("a", status as GitFile["status"], "staged")))).toEqual(["added", "deleted", "renamed", "conflicted", "modified", "modified"]);
  });

  it("groups by folder with the root first and sums the lines", () => {
    const groups = groupByFolder([file("src/b.ts", "staged", "staged", 2, 1), file("README.md", "staged", "staged", 5, 0), file("src/a.ts", "staged", "staged", 1, 1), file("img/x.png", "staged", "staged", null, null)]);
    expect(groups.map((group) => [group.folder, group.files.map((f) => f.path), group.additions, group.deletions, group.binary])).toEqual([
      ["", ["README.md"], 5, 0, false],
      ["img", ["img/x.png"], 0, 0, true],
      ["src", ["src/a.ts", "src/b.ts"], 3, 2, false],
    ]);
    expect(barShare(5, 5, 20)).toEqual({ add: 0.25, del: 0.25 });
  });

  it("maps the commit lines of the log to the commits", () => {
    const tags = milestoneTags(COMMITS, LOG);
    expect(tags.get(COMMITS[0]!.hash)).toEqual(["M-03"]);
    expect(tags.get(COMMITS[2]!.hash)).toEqual(["M-02"]);
    expect(tags.has(COMMITS[1]!.hash)).toBe(false);
  });

  it("turns the GitHub errors into sentences", () => {
    expect(githubErrorText("failed with status 404: {}", true, "a/b")).toContain("does not show a/b to the stored token");
    expect(githubErrorText("failed with status 401: {}", true, "a/b")).toContain("refused the stored token");
    expect(githubErrorText("failed with status 403: {}", false, "a/b")).toContain("60 requests an hour");
    expect(githubErrorText("GitHub API Runs connection failed: dns error", false, "a/b")).toContain("could not be reached");
  });

  it("knows release tags, sync states, check verdicts and run tones", () => {
    expect(["v1.0.0", "1.2", "release-3", "rc-wiki", "latest"].map(isReleaseTag)).toEqual([true, true, true, false, false]);
    expect([syncState(null, 1, 0), syncState("o/m", 0, 0), syncState("o/m", 2, 0), syncState("o/m", 0, 2), syncState("o/m", 1, 1)]).toEqual(["none", "synced", "ahead", "behind", "diverged"]);
    expect([checksVerdict(null), checksVerdict({ passed: 1, failed: 0, pending: 1, skipped: 0 }), checksVerdict({ passed: 3, failed: 0, pending: 0, skipped: 1 })]).toEqual(["none", "running", "passing"]);
    expect(mockGitHubDashboard.workflow_runs.map(runTone)).toEqual(["success", "neutral", "running", "failure"]);
  });
});
