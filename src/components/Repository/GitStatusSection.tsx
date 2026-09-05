import "./GitStatusSection.css";
import { useState } from "react";
import { Icon } from "../Shared/Icon";
import { createGitWorktree, pruneGitWorktrees, removeGitWorktree } from "../../lib/commands";
import type { GitDetails, GitWorktree, SessionInfo } from "../../types";

export interface GitStatusSectionProps {
  gitDetails: GitDetails | null;
  worktrees: GitWorktree[];
  /** Open sessions, so a worktree with a live session is never offered for removal (#18). */
  sessions?: SessionInfo[];
  /** Called after a worktree was created, removed or pruned. */
  onWorktreesChanged?: () => void;
}

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string" && value.trim()) return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}

/** A worktree the operator can remove now: no live session in it, and a clean tree. */
function removalCandidate(worktree: GitWorktree, sessions: SessionInfo[]): boolean {
  if (worktree.prunable || worktree.locked) return false;
  const live = sessions.some((session) => session.status === "running" && session.worktree === worktree.name);
  const clean = worktree.details !== null && worktree.details.files.length === 0;
  return !live && clean;
}

export function GitStatusSection({ gitDetails, worktrees, sessions = [], onWorktreesChanged }: GitStatusSectionProps) {
  const [branch, setBranch] = useState("");
  const [busy, setBusy] = useState(false);
  const [worktreeError, setWorktreeError] = useState<string | null>(null);
  const prunable = worktrees.some((worktree) => worktree.prunable);

  const act = async (action: () => Promise<unknown>) => {
    setBusy(true);
    setWorktreeError(null);
    try {
      await action();
      onWorktreesChanged?.();
    } catch (error) {
      setWorktreeError(errorMessage(error, "The worktree operation failed."));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className={["repository-card", "lt-git-status-section-1"].filter(Boolean).join(" ")}

    >
      <h2
        className="lt-git-status-section-2"
      >
        <Icon name="schema" size={18} className="lt-git-status-section-3"  />
        Local Git Status
      </h2>

      {gitDetails ? (
        <div className="lt-git-status-section-4">
          <div className="repository-metadata-grid">
            {/* Branch */}
            <div
              className="lt-git-status-section-5"
            >
              <div
                className="lt-git-status-section-6"
              >
                Current Branch
              </div>
              <div
                className={["repository-ellipsis", "lt-git-status-section-7"].filter(Boolean).join(" ")}
                title={gitDetails.branch}

              >
                {gitDetails.branch}
              </div>
            </div>

            {/* Commit */}
            <div
              className="lt-git-status-section-5"
            >
              <div
                className="lt-git-status-section-6"
              >
                Active Commit
              </div>
              <div
                className="lt-git-status-section-8"
              >
                {gitDetails.current_commit}
              </div>
            </div>
          </div>

          {/* Sync State info */}
          <div
            className="lt-git-status-section-9"
          >
            <span className="lt-git-status-section-10">
              Tracking Branch Status
            </span>
            {gitDetails.ahead === 0 && gitDetails.behind === 0 ? (
              <span
                className="lt-git-status-section-11"
              >
                In sync with remote
              </span>
            ) : (
              <div className="lt-git-status-section-12">
                {gitDetails.ahead > 0 && (
                  <span
                    className="lt-git-status-section-13"
                  >
                    ↑ {gitDetails.ahead} ahead
                  </span>
                )}
                {gitDetails.behind > 0 && (
                  <span
                    className="lt-git-status-section-14"
                  >
                    ↓ {gitDetails.behind} behind
                  </span>
                )}
              </div>
            )}
          </div>

          {/* Remote URL info */}
          {gitDetails.remote_url && (
            <div
              className={["repository-remote repository-ellipsis", "lt-git-status-section-15"].filter(Boolean).join(" ")}
              title={gitDetails.remote_url}

            >
              Remote:{" "}
              <span className="lt-git-status-section-16">
                {gitDetails.remote_url}
              </span>
            </div>
          )}

          {/* Linked worktrees (#18): create, remove, prune; git's registry is the only source of paths. */}
          <div>
            <div className="lt-git-status-section-17">
              Worktrees · {worktrees.length}
            </div>
            <form
              className="lt-worktree-create"
              onSubmit={(event) => {
                event.preventDefault();
                if (!branch.trim()) return;
                void act(async () => {
                  await createGitWorktree(branch.trim());
                  setBranch("");
                });
              }}
            >
              <input
                className="lt-input lt-input--mono"
                aria-label="New worktree branch"
                placeholder="agent/m-02-t-03-refresh-tokens"
                value={branch}
                onChange={(event) => setBranch(event.target.value)}
                disabled={busy}
              />
              <button type="submit" className="lt-btn" disabled={busy || !branch.trim()}>
                Create
              </button>
              {prunable && (
                <button type="button" className="lt-btn lt-btn--ghost" disabled={busy} onClick={() => void act(pruneGitWorktrees)}>
                  Prune
                </button>
              )}
            </form>
            <div className="lt-git-status-section-25">
              Created beside the repository; a session started in one keeps writing project state to this tree.
            </div>
            {worktreeError && (
              <div role="alert" className="lt-worktree-error">
                {worktreeError}
              </div>
            )}
            {worktrees.length > 0 && (
              <div className="lt-git-status-section-18">
                {worktrees.map((worktree) => (
                  <div
                    key={worktree.name}
                    className="lt-git-status-section-5"
                  >
                    <div className="lt-git-status-section-19">
                      <span
                        className={["repository-ellipsis", "lt-git-status-section-20"].filter(Boolean).join(" ")}
                        title={worktree.path}

                      >
                        {worktree.branch ?? worktree.name}
                      </span>
                      {worktree.head && (
                        <span
                          className="lt-git-status-section-21"
                        >
                          {worktree.head}
                        </span>
                      )}
                      {worktree.prunable && (
                        <span
                          className="lt-git-status-section-22"
                        >
                          PRUNABLE
                        </span>
                      )}
                      {worktree.locked && (
                        <span
                          className="lt-git-status-section-23"
                        >
                          LOCKED
                        </span>
                      )}
                      {worktree.details && (
                        <span className="lt-git-status-section-24">
                          {worktree.details.files.length} changes
                        </span>
                      )}
                      {sessions.some((session) => session.status === "running" && session.worktree === worktree.name) && (
                        <span className="lt-git-status-section-23">LIVE SESSION</span>
                      )}
                      {removalCandidate(worktree, sessions) && (
                        <span className="lt-worktree-candidate" title="No live session and a clean tree: safe to remove when its branch is landed">
                          REMOVABLE
                        </span>
                      )}
                      {!worktree.prunable && (
                        <button
                          type="button"
                          className="lt-btn lt-btn--ghost lt-btn--danger lt-worktree-remove"
                          disabled={busy}
                          aria-label={`Remove worktree ${worktree.name}`}
                          onClick={() => void act(() => removeGitWorktree(worktree.name))}
                        >
                          Remove
                        </button>
                      )}
                    </div>
                    <div
                      className={["repository-ellipsis", "lt-git-status-section-25"].filter(Boolean).join(" ")}
                      title={worktree.path}

                    >
                      {worktree.path}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      ) : (
        <div className="lt-git-status-section-26">Loading git metadata...</div>
      )}
    </div>
  );
}
