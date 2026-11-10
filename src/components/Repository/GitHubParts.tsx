import { useState, type FormEvent } from "react";
import * as commands from "../../lib/commands";
import { describeWorkflowRun, getWorkflowRunStatusStyle } from "../../lib/workflowRunStatus";
import type { GitHubPullRequest, GitHubWorkflowRun } from "../../types";
import { Icon } from "../Shared/Icon";
import { EmptyState, SegmentBar, TooltipRows, useTooltip } from "../Viz";
import { REVIEW_LABEL, ago, checksTotal, checksVerdict, runTone } from "./model";

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string" && value.trim()) return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}

/** The token: a compact setup card without one, a small status line with one. */
export function TokenCard({ hasToken, onChanged }: { hasToken: boolean; onChanged: () => void }) {
  const [open, setOpen] = useState(false);
  const [token, setToken] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (!token.trim()) return;
    setSaving(true);
    setError(null);
    try {
      await commands.saveGitHubPat(token);
      setToken("");
      setOpen(false);
      onChanged();
    } catch (reason) {
      setError(`The token could not be saved: ${errorMessage(reason, "unknown error")}`);
    } finally {
      setSaving(false);
    }
  };

  const remove = async () => {
    if (!confirm("Delete the GitHub token that is stored on this machine?")) return;
    setError(null);
    try {
      await commands.deleteGitHubPat();
      onChanged();
    } catch (reason) {
      setError(`The token could not be deleted: ${errorMessage(reason, "unknown error")}`);
    }
  };

  return (
    <div className={`lt-repo-token${hasToken ? " lt-repo-token--set" : ""}`}>
      <div className="lt-repo-token-row">
        <Icon name="key" size={14} />
        {hasToken ? (
          <span>A GitHub token is stored in the credential store of the system. The app reads reviews and checks.</span>
        ) : (
          <span>
            <b>No GitHub token.</b> Public data only, 60 requests an hour, and no reviews or checks. A fine-grained token with read access to pull requests, actions and checks is enough.
          </span>
        )}
        {hasToken ? (
          <button type="button" className="lt-btn lt-btn--ghost lt-btn--danger" onClick={() => void remove()}>
            Delete token
          </button>
        ) : (
          !open && (
            <button type="button" className="lt-btn" onClick={() => setOpen(true)}>
              Set up a token
            </button>
          )
        )}
      </div>
      {open && !hasToken && (
        <form className="lt-repo-token-form" onSubmit={(event) => void save(event)}>
          <input type="password" className="lt-input lt-input--mono" aria-label="GitHub token" placeholder="github_pat_…" value={token} onChange={(event) => setToken(event.target.value)} />
          <button type="submit" className="lt-btn lt-btn--primary" disabled={saving || !token.trim()}>
            Save
          </button>
          <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setOpen(false)}>
            Cancel
          </button>
        </form>
      )}
      {error && (
        <div role="alert" className="lt-critbox">
          {error}
        </div>
      )}
    </div>
  );
}

const VERDICT_TEXT = { failing: "Checks failing", running: "Checks running", passing: "Checks passing", none: "No checks" } as const;

export function PullCard({ pr }: { pr: GitHubPullRequest }) {
  const verdict = checksVerdict(pr.checks);
  const review = pr.review_state;
  return (
    <article className={`lt-repo-pr lt-repo-pr--${verdict}`} aria-label={`Pull request #${pr.number}: ${pr.title}`}>
      <a href={pr.html_url} target="_blank" rel="noopener noreferrer" className="lt-repo-pr-title">
        <span className="lt-repo-pr-num">#{pr.number}</span> {pr.title}
        <Icon name="open_in_new" size={11} />
      </a>
      <div className="lt-repo-pr-meta">
        {pr.draft && <span className="lt-chip">draft</span>}
        {review && <span className={`lt-repo-review lt-repo-review--${review}`}>{REVIEW_LABEL[review]}</span>}
        <span className="lt-mono" title={pr.head_branch}>
          {pr.head_branch || "—"}
        </span>
        <span>
          {pr.user} · {ago(pr.updated_at)}
        </span>
      </div>
      {pr.checks && checksTotal(pr.checks) > 0 ? (
        <div className="lt-repo-pr-checks">
          <SegmentBar
            height={6}
            ariaLabel={`${VERDICT_TEXT[verdict]} for #${pr.number}`}
            segments={[
              { label: "passed", value: pr.checks.passed, color: "var(--good)" },
              { label: "failed", value: pr.checks.failed, color: "var(--crit)" },
              { label: "running", value: pr.checks.pending, color: "var(--info)" },
              { label: "skipped", value: pr.checks.skipped, color: "var(--dim)" },
            ]}
          />
          <span className={`lt-repo-verdict lt-repo-verdict--${verdict}`}>{VERDICT_TEXT[verdict]}</span>
        </div>
      ) : (
        <div className="lt-dim lt-repo-pr-nochecks">{pr.checks ? "No checks" : "Checks need a token"}</div>
      )}
    </article>
  );
}

function RunTile({ run, onOpen }: { run: GitHubWorkflowRun; onOpen: () => void }) {
  const style = getWorkflowRunStatusStyle(run.status, run.conclusion);
  const tone = runTone(run);
  const tooltip = useTooltip(
    <TooltipRows
      title={run.name}
      rows={[
        ["Status", style.label],
        ["Branch", run.head_branch],
        ["Run", `#${run.run_number}${run.run_attempt > 1 ? ` (attempt ${run.run_attempt})` : ""}`],
        ["Started", ago(run.created_at)],
      ]}
      note={run.display_title}
    />,
  );
  return (
    <button type="button" className={`lt-repo-run lt-repo-run--${tone}`} aria-label={`View details for run ${describeWorkflowRun(run)}`} onClick={onOpen} {...tooltip}>
      <span className="lt-repo-run-mark" aria-hidden="true">
        <Icon name={style.icon} size={13} />
      </span>
      <span className="lt-repo-run-name">{run.name}</span>
      <span className="lt-repo-run-branch lt-mono">{run.head_branch}</span>
      <span className={["lt-repo-run-badge", "lt-workflow-badge", style.className].join(" ")}>{style.label}</span>
      <span className="lt-dim lt-repo-run-when">{ago(run.created_at)}</span>
    </button>
  );
}

export function RunLane({ runs, onOpen }: { runs: GitHubWorkflowRun[]; onOpen: (run: GitHubWorkflowRun) => void }) {
  if (runs.length === 0) return <EmptyState compact title="No workflow runs" hint="The runs of GitHub Actions show here." />;
  const tones = runs.map(runTone);
  const count = (tone: string) => tones.filter((value) => value === tone).length;
  return (
    <>
      <div className="lt-repo-runstrip" role="img" aria-label={`Last ${runs.length} runs, newest first: ${count("success")} succeeded, ${count("failure")} failed, ${count("running")} running, ${count("neutral")} other`}>
        {runs.map((run) => (
          <span key={run.id} className={`lt-repo-runstrip-cell lt-repo-runstrip-cell--${runTone(run)}`} />
        ))}
      </div>
      <div className="lt-repo-runs lt-stagger">
        {runs.map((run) => (
          <RunTile key={run.id} run={run} onOpen={() => onOpen(run)} />
        ))}
      </div>
    </>
  );
}
