import "./WorkflowRunModal.css";
import "./RepositoryModals.css";
import { Icon } from "../Shared/Icon";
import { useDialog } from "../../hooks/useDialog";
import type { GitHubWorkflowRun } from "../../types";
import { getWorkflowRunStatusStyle } from "../../lib/workflowRunStatus";
import "./RepositoryView.css";

interface WorkflowRunModalProps {
  run: GitHubWorkflowRun;
  onClose: () => void;
}

const EMPTY = "—";

function formatTimestamp(value: string | null | undefined): string {
  if (!value) return EMPTY;
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? EMPTY : date.toLocaleString();
}

function text(value: string | null | undefined): string {
  return value && value.trim() ? value : EMPTY;
}

function Field({ label, value, mono }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="repository-run-field">
      <div className="lt-workflow-run-modal-1">
        {label}
      </div>
      <div
        className={["repository-ellipsis", "lt-workflow-run-modal-3", (mono ? "lt-workflow-run-modal-2" : "")].filter(Boolean).join(" ")}
        title={value}

      >
        {value}
      </div>
    </div>
  );
}

export function WorkflowRunModal({ run, onClose }: WorkflowRunModalProps) {
  const { dialogRef, handleKeyDown } = useDialog<HTMLDivElement>({ isOpen: true, onClose });
  const s = getWorkflowRunStatusStyle(run.status, run.conclusion);

  return (
    <div
      className="repository-diff-overlay"
      role="presentation"
      onKeyDown={handleKeyDown}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      {/* eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
      <div
        ref={dialogRef}
        className="repository-diff-modal repository-run-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="repository-run-title"
        tabIndex={-1}
        onMouseDown={(event) => event.stopPropagation()}
      >
        <div className="repository-diff-header">
          <div className="repository-diff-header-copy">
            <div className="lt-workflow-run-modal-4">
              <h2 id="repository-run-title" className={["repository-ellipsis", "lt-workflow-run-modal-5"].filter(Boolean).join(" ")} title={run.name} >
                {text(run.name)}
                {run.run_number > 0 && (
                  <span className="lt-workflow-run-modal-6"> #{run.run_number}</span>
                )}
                {run.run_attempt > 1 && (
                  <span className="lt-workflow-run-modal-6"> · attempt {run.run_attempt}</span>
                )}
              </h2>
              <span
                className={["lt-workflow-run-modal-7", "lt-workflow-badge", s.className].join(" ")}
              >
                <Icon name={s.icon} size={13} />
                {s.label}
              </span>
            </div>
            {run.display_title && run.display_title !== run.name && (
              <div className={["repository-ellipsis", "lt-workflow-run-modal-8"].filter(Boolean).join(" ")} title={run.display_title} >
                {run.display_title}
              </div>
            )}
          </div>
          <button
            type="button"
            aria-label="Close run details"
            onClick={onClose}
            className="lt-workflow-run-modal-9"
          >
            <Icon name="close" size={20} />
          </button>
        </div>

        <div className="repository-run-body">
          <div className="repository-run-grid">
            <Field label="Branch" value={text(run.head_branch)} mono />
            <Field label="Triggering event" value={text(run.event)} />
            <Field label="Commit" value={run.head_sha ? run.head_sha.slice(0, 12) : EMPTY} mono />
            <Field label="Triggered by" value={text(run.actor)} />
            <Field label="Created" value={formatTimestamp(run.created_at)} />
            <Field label="Started" value={formatTimestamp(run.run_started_at)} />
            <Field label="Updated" value={formatTimestamp(run.updated_at)} />
            <Field label="Status" value={run.conclusion ? `${run.status} / ${run.conclusion}` : text(run.status)} />
          </div>

          <a
            href={run.html_url}
            target="_blank"
            rel="noopener noreferrer"
            className="lt-workflow-run-modal-10"
          >
            <Icon name="open_in_new" size={16} />
            Open on GitHub
          </a>
        </div>
      </div>
    </div>
  );
}
