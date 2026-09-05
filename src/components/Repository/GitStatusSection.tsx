import "./GitStatusSection.css";
import { Icon } from "../Shared/Icon";
import type { GitDetails, GitWorktree } from "../../types";

export interface GitStatusSectionProps {
  gitDetails: GitDetails | null;
  worktrees: GitWorktree[];
}

export function GitStatusSection({ gitDetails, worktrees }: GitStatusSectionProps) {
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

          {/* Linked worktrees */}
          {worktrees.length > 0 && (
            <div>
              <div
                className="lt-git-status-section-17"
              >
                Worktrees · {worktrees.length}
              </div>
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
            </div>
          )}
        </div>
      ) : (
        <div className="lt-git-status-section-26">Loading git metadata...</div>
      )}
    </div>
  );
}
