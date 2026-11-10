import type { GitCommit, GitFile, GitHubChecks, GitHubPullRequest, GitHubWorkflowRun, GitWorktree, LogEntry } from "../../types";

/** The kind of change of a file, for its icon and its colour. */
export type ChangeKind = "added" | "modified" | "deleted" | "renamed" | "conflicted";

export function changeKind(file: GitFile): ChangeKind {
  if (file.status === "untracked") return "added";
  if (file.status === "deleted") return "deleted";
  if (file.status === "renamed") return "renamed";
  if (file.status === "conflicted") return "conflicted";
  return "modified";
}

export const CHANGE_LABEL: Record<ChangeKind, string> = {
  added: "untracked",
  modified: "modified",
  deleted: "deleted",
  renamed: "renamed",
  conflicted: "conflicted",
};

export function folderOf(path: string): string {
  const at = path.lastIndexOf("/");
  return at < 0 ? "" : path.slice(0, at);
}

export function fileName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

export interface FolderGroup {
  folder: string;
  files: GitFile[];
  additions: number;
  deletions: number;
  /** True when each file of the folder is binary: no line counts. */
  binary: boolean;
}

/** The changed files by folder: the folders by path (the root first), the files by name. */
export function groupByFolder(files: GitFile[]): FolderGroup[] {
  const groups = new Map<string, FolderGroup>();
  for (const file of files) {
    const folder = folderOf(file.path);
    const group = groups.get(folder) ?? { folder, files: [], additions: 0, deletions: 0, binary: true };
    group.files.push(file);
    if (file.additions !== null) group.binary = false;
    group.additions += file.additions ?? 0;
    group.deletions += file.deletions ?? 0;
    groups.set(folder, group);
  }
  for (const group of groups.values()) group.files.sort((a, b) => fileName(a.path).localeCompare(fileName(b.path)) || a.diff_target.localeCompare(b.diff_target));
  return [...groups.values()].sort((a, b) => (a.folder === "" ? -1 : b.folder === "" ? 1 : a.folder.localeCompare(b.folder)));
}

export function lineTotals(files: GitFile[]): { additions: number; deletions: number } {
  return files.reduce((total, file) => ({ additions: total.additions + (file.additions ?? 0), deletions: total.deletions + (file.deletions ?? 0) }), { additions: 0, deletions: 0 });
}

/** The width of the +/− bar of a row, from 0 to 1, against the largest row. */
export function barShare(additions: number, deletions: number, largest: number): { add: number; del: number } {
  if (largest <= 0) return { add: 0, del: 0 };
  return { add: additions / largest, del: deletions / largest };
}

/** A release tag: `v1.0.0`, `1.2`, `release-3`. */
export function isReleaseTag(tag: string): boolean {
  return /^v?\d+(\.\d+)+/.test(tag) || /^release[-/]/i.test(tag);
}

/**
 * The milestones of each commit, from the `commit` lines of the kit log. A
 * line names a milestone in its target and a short or full hash in its text.
 */
export function milestoneTags(commits: GitCommit[], log: LogEntry[]): Map<string, string[]> {
  const tags = new Map<string, string[]>();
  for (const entry of log) {
    if (entry.kind !== "commit" || !entry.target) continue;
    const milestone = entry.target.split("/")[0]!.trim();
    if (!/^M-\d+$/.test(milestone)) continue;
    for (const candidate of entry.message.match(/\b[0-9a-f]{7,40}\b/g) ?? []) {
      const commit = commits.find((item) => item.hash.startsWith(candidate));
      if (!commit) continue;
      const list = tags.get(commit.hash) ?? [];
      if (!list.includes(milestone)) list.push(milestone);
      tags.set(commit.hash, list);
    }
  }
  return tags;
}

/** `just now`, `12 min ago`, `3 h ago`, `yesterday`, `5 d ago`, or the date. */
export function ago(iso: string, now: Date = new Date()): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return iso;
  const minutes = Math.floor((now.getTime() - at.getTime()) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  if (days === 1) return "yesterday";
  if (days < 30) return `${days} d ago`;
  return iso.slice(0, 10);
}

export type SyncState = "none" | "synced" | "ahead" | "behind" | "diverged";

export function syncState(upstream: string | null | undefined, ahead: number, behind: number): SyncState {
  if (!upstream) return "none";
  if (ahead > 0 && behind > 0) return "diverged";
  if (ahead > 0) return "ahead";
  if (behind > 0) return "behind";
  return "synced";
}

/** A worktree the operator can remove now: a clean tree that is not locked. */
export function removalCandidate(worktree: GitWorktree): boolean {
  if (worktree.prunable || worktree.locked) return false;
  return worktree.details !== null && worktree.details.files.length === 0;
}

export const REVIEW_LABEL: Record<NonNullable<GitHubPullRequest["review_state"]>, string> = {
  approved: "Approved",
  changes_requested: "Changes requested",
  commented: "Commented",
  review_required: "Review required",
};

export function checksTotal(checks: GitHubChecks | null): number {
  return checks ? checks.passed + checks.failed + checks.pending + checks.skipped : 0;
}

/** `failing`, `running`, `passing`, or `none`. */
export function checksVerdict(checks: GitHubChecks | null): "failing" | "running" | "passing" | "none" {
  if (!checks || checksTotal(checks) === 0) return "none";
  if (checks.failed > 0) return "failing";
  if (checks.pending > 0) return "running";
  return "passing";
}

export type RunTone = "running" | "success" | "failure" | "neutral";

export function runTone(run: GitHubWorkflowRun): RunTone {
  if (run.status !== "completed") return "running";
  if (run.conclusion === "success") return "success";
  if (run.conclusion && ["failure", "timed_out", "startup_failure", "action_required"].includes(run.conclusion)) return "failure";
  return "neutral";
}

/**
 * A sentence that the operator can act on for a failed GitHub call. GitHub
 * answers 404 for a private repository when the token is missing or cannot
 * see it, so a 404 is not always a missing repository.
 */
export function githubErrorText(error: string, hasToken: boolean, repository: string): string {
  const status = /status (\d{3})/.exec(error)?.[1];
  if (status === "404") {
    return hasToken
      ? `GitHub does not show ${repository} to the stored token. Give the token read access to this repository.`
      : `GitHub does not show ${repository} without a token. The repository is private, or it does not exist. Set up a token with read access to it.`;
  }
  if (status === "401") return "GitHub refused the stored token. It is expired or revoked: replace it.";
  if (status === "403" || status === "429") {
    return hasToken ? "GitHub refused the request: the token has no access, or the rate limit is used up. Try again later." : "GitHub refused the request: the public limit of 60 requests an hour is used up. Set up a token, or try again later.";
  }
  if (/connection failed|dns|timed out|network/i.test(error)) return "GitHub could not be reached. Check the connection and select Refresh.";
  return `GitHub did not answer: ${error.split(": {")[0]}`;
}
