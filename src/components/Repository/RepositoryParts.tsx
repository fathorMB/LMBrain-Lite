import { useState, type FormEvent } from "react";
import type { GitCommit, GitDetails, GitFile, GitWorktree } from "../../types";
import { Icon } from "../Shared/Icon";
import { AnimatedNumber, EmptyState, TooltipRows, useTooltip } from "../Viz";
import { CHANGE_LABEL, ago, barShare, changeKind, fileName, groupByFolder, isReleaseTag, lineTotals, removalCandidate, syncState, type ChangeKind } from "./model";

// ─── Branch header ───────────────────────────────────────────────

const SYNC_TEXT = {
  none: "No upstream branch",
  synced: "In sync with the upstream",
  ahead: "Ahead of the upstream",
  behind: "Behind the upstream",
  diverged: "Ahead and behind the upstream",
} as const;

export function BranchHeader({ details, worktrees }: { details: GitDetails; worktrees: number }) {
  const sync = syncState(details.upstream, details.ahead, details.behind);
  const totals = lineTotals(details.files);
  const dirty = details.files.length > 0;
  return (
    <section className="lt-repo-hero" aria-label={`Branch ${details.branch} at ${details.current_commit}. ${SYNC_TEXT[sync]}${details.upstream ? ` ${details.upstream}` : ""}: ${details.ahead} ahead, ${details.behind} behind. ${dirty ? `${details.files.length} changed files` : "Clean"}.`}>
      <div className="lt-repo-hero-main">
        <div className="lt-repo-eyebrow">
          <Icon name="branch" size={13} /> Current branch
        </div>
        <h2 className="lt-repo-branch" title={details.branch}>
          {details.branch}
        </h2>
        <div className="lt-repo-head">
          {details.head_subject ? (
            <>
              <code>{details.current_commit}</code>
              <span title={details.head_subject}>{details.head_subject}</span>
            </>
          ) : (
            <span>No commit yet</span>
          )}
        </div>
        {details.remote_url && (
          <div className="lt-repo-remote lt-mono" title={details.remote_url}>
            {details.owner && details.repo ? `${details.owner}/${details.repo}` : details.remote_url}
          </div>
        )}
      </div>
      <div className={`lt-repo-sync lt-repo-sync--${sync}`}>
        <div className="lt-repo-sync-label">{details.upstream ?? "no upstream"}</div>
        <div className="lt-repo-sync-counts">
          <span className="lt-repo-ahead" title="Commits that the upstream does not have">
            ↑ <AnimatedNumber value={details.ahead} />
          </span>
          <span className="lt-repo-behind" title="Commits of the upstream that this branch does not have">
            ↓ <AnimatedNumber value={details.behind} />
          </span>
        </div>
        <div className="lt-repo-sync-text">{SYNC_TEXT[sync]}</div>
      </div>
      <div className="lt-repo-hero-side">
        <span key={`${details.current_commit}:${details.files.length}`} className={`lt-repo-state lt-repo-state--${dirty ? "dirty" : "clean"}`} role="status">
          <span className="lt-repo-state-dot" aria-hidden="true" />
          {dirty ? `${details.files.length} changed` : "Clean"}
        </span>
        {dirty && (
          <span className="lt-repo-lines lt-mono">
            <span className="lt-repo-add">+{totals.additions}</span> <span className="lt-repo-del">−{totals.deletions}</span>
          </span>
        )}
        <span className="lt-dim">
          {worktrees} {worktrees === 1 ? "worktree" : "worktrees"}
        </span>
      </div>
    </section>
  );
}

// ─── Change map ──────────────────────────────────────────────────

const KIND_ICON: Record<ChangeKind, string> = { added: "plus", modified: "edit_document", deleted: "remove", renamed: "arrow", conflicted: "warning" };

function LineBar({ additions, deletions, largest, label }: { additions: number | null; deletions: number | null; largest: number; label: string }) {
  const share = barShare(additions ?? 0, deletions ?? 0, largest);
  const tooltip = useTooltip(
    additions === null ? (
      <TooltipRows title={label} note="Binary file: no line counts." />
    ) : (
      <TooltipRows
        title={label}
        rows={[
          ["Added", `+${additions}`],
          ["Removed", `−${deletions ?? 0}`],
        ]}
      />
    ),
  );
  return (
    <span className="lt-repo-bar" aria-hidden="true" {...tooltip}>
      <span className="lt-repo-bar-add" style={{ width: `${share.add * 100}%` }} />
      <span className="lt-repo-bar-del" style={{ width: `${share.del * 100}%` }} />
    </span>
  );
}

function counts(additions: number | null, deletions: number | null): string {
  if (additions === null) return "binary";
  if (additions === 0 && !deletions) return "no line change";
  return `+${additions} −${deletions ?? 0}`;
}

export function ChangeMap({ files, scopeLabel, onOpen }: { files: GitFile[]; scopeLabel: string; onOpen: (file: GitFile) => void }) {
  if (files.length === 0) {
    return <EmptyState compact illustration={<Icon name="check_circle" size={24} />} title="Working directory clean" hint={`No change in ${scopeLabel}.`} />;
  }
  const groups = groupByFolder(files);
  const largestFile = Math.max(1, ...files.map((file) => (file.additions ?? 0) + (file.deletions ?? 0)));
  const largestFolder = Math.max(1, ...groups.map((group) => group.additions + group.deletions));
  return (
    <div className="lt-repo-map">
      {groups.map((group) => (
        <section key={group.folder} className="lt-repo-folder" aria-label={`${group.folder || "Repository root"}: ${group.files.length} files, +${group.additions} −${group.deletions}`}>
          <header>
            <Icon name="folder" size={13} />
            <span className="lt-repo-folder-name">{group.folder || "/"}</span>
            <span className="lt-repo-folder-count">{group.files.length}</span>
            <span className="lt-repo-counts lt-mono">{counts(group.binary ? null : group.additions, group.deletions)}</span>
            <LineBar additions={group.binary ? null : group.additions} deletions={group.deletions} largest={largestFolder} label={group.folder || "Repository root"} />
          </header>
          <ul>
            {group.files.map((file) => {
              const kind = changeKind(file);
              return (
                <li key={`${file.diff_target}:${file.path}`}>
                  <button type="button" className={`lt-repo-file lt-repo-file--${kind}`} aria-label={`View diff for ${file.path}, status ${file.status}, ${file.diff_target}, ${counts(file.additions, file.deletions)}`} onClick={() => onOpen(file)}>
                    <span className="lt-repo-kind" title={CHANGE_LABEL[kind]}>
                      <Icon name={KIND_ICON[kind]} size={12} />
                    </span>
                    <span className="lt-repo-file-name" title={file.path}>
                      {fileName(file.path)}
                      {file.original_path && <span className="lt-dim"> ← {fileName(file.original_path)}</span>}
                    </span>
                    <span className={`lt-repo-target lt-repo-target--${file.diff_target}`}>{file.diff_target}</span>
                    <span className="lt-repo-counts lt-mono">{counts(file.additions, file.deletions)}</span>
                    <LineBar additions={file.additions} deletions={file.deletions} largest={largestFile} label={file.path} />
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
    </div>
  );
}

// ─── Commit timeline ─────────────────────────────────────────────

export function CommitTimeline({ commits, milestones, onMilestone }: { commits: GitCommit[]; milestones: Map<string, string[]>; onMilestone: (id: string) => void }) {
  if (commits.length === 0) return <EmptyState compact title="No commits yet" hint="The first commit shows here." />;
  return (
    <ol className="lt-repo-commits lt-stagger" aria-label={`${commits.length} recent commits`}>
      {commits.map((commit, index) => {
        const tags = milestones.get(commit.hash) ?? [];
        const release = commit.tags.some(isReleaseTag);
        return (
          <li key={commit.hash} className={["lt-repo-commit", index === 0 ? "is-head" : "", release ? "is-release" : ""].filter(Boolean).join(" ")}>
            <span className="lt-repo-commit-dot" aria-hidden="true" />
            <div className="lt-repo-commit-body">
              <div className="lt-repo-commit-subject" title={commit.subject}>
                {commit.subject}
              </div>
              <div className="lt-repo-commit-meta">
                <code>{commit.short_hash}</code>
                <span>{commit.author}</span>
                <time dateTime={commit.date} title={commit.date}>
                  {ago(commit.date)}
                </time>
                {commit.tags.map((tag) => (
                  <span key={tag} className={`lt-repo-tag${isReleaseTag(tag) ? " lt-repo-tag--release" : ""}`}>
                    <Icon name="hex" size={10} /> {tag}
                  </span>
                ))}
                {tags.map((milestone) => (
                  <button key={milestone} type="button" className="lt-repo-tag lt-repo-tag--milestone" onClick={() => onMilestone(milestone)} aria-label={`Open ${milestone} on the Roadmap`}>
                    {milestone}
                  </button>
                ))}
              </div>
            </div>
          </li>
        );
      })}
    </ol>
  );
}

// ─── Worktrees ───────────────────────────────────────────────────

export function WorktreeCards({
  worktrees,
  busy,
  error,
  scope,
  onCreate,
  onRemove,
  onPrune,
  onScope,
}: {
  worktrees: GitWorktree[];
  busy: boolean;
  error: string | null;
  scope: string;
  onCreate: (branch: string) => Promise<void>;
  onRemove: (name: string) => void;
  onPrune: () => void;
  onScope: (name: string) => void;
}) {
  const [branch, setBranch] = useState("");
  const prunable = worktrees.some((worktree) => worktree.prunable);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (!branch.trim()) return;
    void onCreate(branch.trim()).then(() => setBranch(""));
  };
  return (
    <div className="lt-repo-wt">
      <form className="lt-repo-wt-create" onSubmit={submit}>
        <input className="lt-input lt-input--mono" aria-label="New worktree branch" placeholder="agent/m-02-t-03-refresh-tokens" value={branch} onChange={(event) => setBranch(event.target.value)} disabled={busy} />
        <button type="submit" className="lt-btn" disabled={busy || !branch.trim()}>
          <Icon name="plus" size={13} /> Create
        </button>
        {prunable && (
          <button type="button" className="lt-btn lt-btn--ghost" disabled={busy} onClick={onPrune}>
            Prune
          </button>
        )}
      </form>
      <p className="lt-dim lt-repo-wt-hint">Created beside the repository. An agent started in one keeps writing project state to this tree.</p>
      {error && (
        <div role="alert" className="lt-critbox">
          {error}
        </div>
      )}
      {worktrees.length === 0 ? (
        <EmptyState compact title="No linked worktree" hint="Create one to give an agent its own branch and folder." />
      ) : (
        <div className="lt-repo-wt-grid">
          {worktrees.map((worktree) => {
            const files = worktree.details?.files ?? [];
            const totals = lineTotals(files);
            const state = worktree.prunable ? "prunable" : files.length > 0 ? "dirty" : "clean";
            return (
              <article key={worktree.name} className={`lt-repo-wt-card lt-repo-wt-card--${state}${scope === worktree.name ? " is-scoped" : ""}`} aria-label={`Worktree ${worktree.branch ?? worktree.name}, ${state}`}>
                <header>
                  <Icon name="branch" size={13} />
                  <b title={worktree.branch ?? worktree.name}>{worktree.branch ?? worktree.name}</b>
                  {worktree.head && <code>{worktree.head}</code>}
                </header>
                <div className="lt-repo-wt-path lt-mono" title={worktree.path}>
                  {worktree.path}
                </div>
                <div className="lt-repo-wt-chips">
                  <span className={`lt-repo-state lt-repo-state--${state === "dirty" ? "dirty" : state === "clean" ? "clean" : "warn"}`}>
                    <span className="lt-repo-state-dot" aria-hidden="true" />
                    {state === "dirty" ? `${files.length} changed` : state}
                  </span>
                  {files.length > 0 && (
                    <span className="lt-repo-lines lt-mono">
                      <span className="lt-repo-add">+{totals.additions}</span> <span className="lt-repo-del">−{totals.deletions}</span>
                    </span>
                  )}
                  {worktree.locked && <span className="lt-chip">locked</span>}
                  {removalCandidate(worktree) && (
                    <span className="lt-chip lt-repo-removable" title="A clean tree: safe to remove when its branch is landed">
                      removable
                    </span>
                  )}
                </div>
                <footer>
                  {!worktree.prunable && files.length > 0 && (
                    <button type="button" className="lt-btn lt-btn--ghost" aria-pressed={scope === worktree.name} onClick={() => onScope(scope === worktree.name ? "" : worktree.name)}>
                      {scope === worktree.name ? "Show main tree" : "Show changes"}
                    </button>
                  )}
                  {!worktree.prunable && (
                    <button type="button" className="lt-btn lt-btn--ghost lt-btn--danger" disabled={busy} aria-label={`Remove worktree ${worktree.name}`} onClick={() => onRemove(worktree.name)}>
                      Remove
                    </button>
                  )}
                </footer>
              </article>
            );
          })}
        </div>
      )}
    </div>
  );
}
