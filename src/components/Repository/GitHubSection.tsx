import "./GitHubSection.css";
import { Icon } from "../Shared/Icon";
import { useState } from "react";
import * as commands from "../../lib/commands";
import type { GitHubDashboard, GitHubWorkflowRun } from "../../types";
import { describeWorkflowRun, getWorkflowRunStatusStyle } from "../../lib/workflowRunStatus";

export interface GitHubSectionProps {
  githubDashboard: GitHubDashboard | null;
  hasToken: boolean;
  onTokenChanged: () => void;
  onSelectRun: (run: GitHubWorkflowRun) => void;
}

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string") return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}

export function GitHubSection({
  githubDashboard,
  hasToken,
  onTokenChanged,
  onSelectRun,
}: GitHubSectionProps) {
  const [newToken, setNewToken] = useState("");
  const [showTokenInput, setShowTokenInput] = useState(false);
  const [savingToken, setSavingToken] = useState(false);

  const handleSaveToken = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newToken.trim()) return;

    setSavingToken(true);
    try {
      await commands.saveGitHubPat(newToken);
      setNewToken("");
      setShowTokenInput(false);
      onTokenChanged();
    } catch (error) {
      alert("Failed to save token: " + errorMessage(error, "Unknown error"));
    } finally {
      setSavingToken(false);
    }
  };

  const handleClearToken = async () => {
    if (!confirm("Are you sure you want to delete the stored GitHub PAT?")) return;
    try {
      await commands.deleteGitHubPat();
      onTokenChanged();
    } catch (error) {
      alert("Failed to delete token: " + errorMessage(error, "Unknown error"));
    }
  };

  return (
    <div className={["repository-column", "lt-git-hub-section-1"].filter(Boolean).join(" ")} >
      {/* GitHub Token configuration panel */}
      <div
        className={["repository-card", "lt-git-hub-section-2"].filter(Boolean).join(" ")}

      >
        <div className="lt-git-hub-section-3">
          <h2
            className="lt-git-hub-section-4"
          >
            <Icon name="key" size={18} className="lt-git-hub-section-5"  />
            GitHub Authentication
          </h2>

          <span
            className={["lt-git-hub-section-10", (hasToken ? "lt-git-hub-section-6" : "lt-git-hub-section-7"), (hasToken ? "lt-git-hub-section-8" : "lt-git-hub-section-9")].filter(Boolean).join(" ")}
          >
            {hasToken ? "SECURELY CONFIGURED" : "NO TOKEN"}
          </span>
        </div>

        {!hasToken && !showTokenInput && (
          <div>
            <p className="lt-git-hub-section-11">
              No Personal Access Token (PAT) configured. Storing a PAT enables secure calls to the GitHub API for checking private repos, branch status, and PRs.
            </p>
            <button
              type="button"
              onClick={() => setShowTokenInput(true)}
              className="lt-git-hub-section-12"
            >
              Setup GitHub PAT Token
            </button>
          </div>
        )}

        {showTokenInput && (
          <form onSubmit={handleSaveToken} className="lt-git-hub-section-13">
            <div className="lt-git-hub-section-14">
              Enter GitHub PAT (stored safely in your OS keyring):
            </div>
            <div className="lt-git-hub-section-15">
              <input
                type="password"
                value={newToken}
                onChange={(e) => setNewToken(e.target.value)}
                placeholder="ghp_..."
                className="lt-git-hub-section-16"
              />
              <button
                type="submit"
                disabled={savingToken || !newToken.trim()}
                className={["lt-git-hub-section-19", (savingToken || !newToken.trim() ? "lt-git-hub-section-17" : "lt-git-hub-section-18")].filter(Boolean).join(" ")}
              >
                Save
              </button>
              <button
                type="button"
                onClick={() => setShowTokenInput(false)}
                className="lt-git-hub-section-20"
              >
                Cancel
              </button>
            </div>
          </form>
        )}

        {hasToken && (
          <div className="lt-git-hub-section-21">
            <span className="lt-git-hub-section-14">
              PAT token is securely stored in Windows Credential Manager.
            </span>
            <button
              type="button"
              onClick={handleClearToken}
              className="lt-git-hub-section-22"
            >
              Delete Token
            </button>
          </div>
        )}
      </div>

      {/* GitHub Pull Requests List */}
      <div
        className={["repository-card", "lt-git-hub-section-2"].filter(Boolean).join(" ")}

      >
        <h2
          className="lt-git-hub-section-23"
        >
          <Icon name="call_merge" size={18} className="lt-git-hub-section-5"  />
          GitHub Open Pull Requests
        </h2>

        <div className="lt-git-hub-section-24">
          {githubDashboard && githubDashboard.pull_requests.length === 0 && (
            <div className="lt-git-hub-section-25">
              No open pull requests found.
            </div>
          )}

          {!githubDashboard && (
            <div className="lt-git-hub-section-25">
              No remote delivery info (public rate limits or missing token).
            </div>
          )}

          {githubDashboard &&
            githubDashboard.pull_requests.map((pr) => (
              <a
                key={pr.number}
                href={pr.html_url}
                target="_blank"
                rel="noopener noreferrer"
                className="lt-git-hub-section-26"
              >
                <div className="lt-git-hub-section-27">
                  <span
                    className={["repository-link-copy repository-ellipsis", "lt-git-hub-section-28"].filter(Boolean).join(" ")}

                  >
                    #{pr.number} {pr.title}
                  </span>
                  {pr.draft && (
                    <span
                      className="lt-git-hub-section-29"
                    >
                      DRAFT
                    </span>
                  )}
                </div>
                <div className="lt-git-hub-section-30">
                  <span>Opened by {pr.user}</span>
                  <span>{new Date(pr.created_at).toLocaleDateString()}</span>
                </div>
              </a>
            ))}
        </div>
      </div>

      {/* GitHub Actions Workflows List */}
      <div
        className={["repository-card", "lt-git-hub-section-2"].filter(Boolean).join(" ")}

      >
        <h2
          className="lt-git-hub-section-23"
        >
          <Icon name="cycle" size={18} className="lt-git-hub-section-5"  />
          GitHub Actions Runs
        </h2>

        <div className="lt-git-hub-section-24">
          {githubDashboard && githubDashboard.workflow_runs.length === 0 && (
            <div className="lt-git-hub-section-25">
              No workflow runs found.
            </div>
          )}

          {!githubDashboard && (
            <div className="lt-git-hub-section-25">
              No workflow run statistics available.
            </div>
          )}

          {githubDashboard &&
            githubDashboard.workflow_runs.map((run) => {
              const s = getWorkflowRunStatusStyle(run.status, run.conclusion);
              return (
                <button
                  type="button"
                  key={run.id}
                  aria-label={`View details for run ${describeWorkflowRun(run)}`}
                  onClick={() => onSelectRun(run)}
                  className="lt-git-hub-section-31"
                >
                  <Icon name={s.icon} size={20}
                    className={[s.className, s.spin ? "spin-icon" : ""].filter(Boolean).join(" ")}
                   />

                  <div className="lt-git-hub-section-32">
                    <div className={["repository-ellipsis", "lt-git-hub-section-33"].filter(Boolean).join(" ")} >
                      {run.name}
                    </div>
                    <div className="lt-git-hub-section-34">
                      branch:{" "}
                      <span className="lt-git-hub-section-35">
                        {run.head_branch}
                      </span>
                    </div>
                  </div>

                  <div className="lt-git-hub-section-36">
                    <span
                      className={["lt-git-hub-section-37", "lt-workflow-badge", s.className].join(" ")}
                    >
                      {s.label}
                    </span>
                    <span className="lt-git-hub-section-38">
                      {new Date(run.created_at).toLocaleDateString()}
                    </span>
                  </div>
                </button>
              );
            })}
        </div>
      </div>
    </div>
  );
}
