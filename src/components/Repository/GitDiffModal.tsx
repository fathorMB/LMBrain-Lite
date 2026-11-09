import "./GitDiffModal.css";
import "./RepositoryModals.css";
import { useEffect, useMemo, useState } from "react";
import * as commands from "../../lib/commands";
import { parseUnifiedDiff } from "../../lib/gitDiff";
import type { GitFile, GitFileDiff } from "../../types";
import { ModalCloseButton } from "../Layout/ModalCloseButton";
import { useDialog } from "../../hooks/useDialog";
import "./RepositoryView.css";

interface GitDiffModalProps {
  file: GitFile;
  /** Worktree name when the file belongs to a linked worktree; main tree otherwise. */
  worktree?: string;
  onClose: () => void;
}

const PREVIEW_LINE_LIMIT = 5000;

function message(value: unknown): string {
  if (typeof value === "string") return value;
  if (value instanceof Error && value.message) return value.message;
  return "Git could not load this diff";
}

export function GitDiffModal({ file, worktree, onClose }: GitDiffModalProps) {
  const [result, setResult] = useState<GitFileDiff | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { dialogRef, handleKeyDown } = useDialog<HTMLDivElement>({ isOpen: true, onClose });

  useEffect(() => {
    let active = true;
    commands
      .getGitFileDiff(file.path, file.diff_target, worktree)
      .then((nextResult) => {
        if (active) setResult(nextResult);
      })
      .catch((reason: unknown) => {
        if (active) setError(message(reason));
      });
    return () => {
      active = false;
    };
  }, [file.diff_target, file.path, worktree]);

  const lines = useMemo(() => parseUnifiedDiff(result?.diff ?? ""), [result?.diff]);
  const visibleLines = lines.slice(0, PREVIEW_LINE_LIMIT);
  const linesTruncated = lines.length > PREVIEW_LINE_LIMIT;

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
        className="repository-diff-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="repository-diff-title"
        tabIndex={-1}
        onMouseDown={(event) => event.stopPropagation()}
      >
        <div className="repository-diff-header">
          <div className="repository-diff-header-copy">
            <div className="lt-git-diff-modal-1">
              <h2 id="repository-diff-title" className={["repository-ellipsis", "lt-git-diff-modal-2"].filter(Boolean).join(" ")} title={file.path} >
                {file.path}
              </h2>
              <span className="lt-git-diff-modal-3">
                {file.status}
              </span>
            </div>
            <div className="lt-git-diff-modal-4">
              {file.diff_target === "staged" ? "Index changes" : file.diff_target === "untracked" ? "Untracked file" : "Working tree changes"}
            </div>
          </div>
          <ModalCloseButton label="Close diff" onClick={onClose} />
        </div>

        {(result?.truncated || linesTruncated) && (
          <div role="status" className="lt-git-diff-modal-5">
            {result?.truncated
              ? "Diff truncated at 512 KiB. Use a dedicated source-control tool for the complete patch."
              : `Preview limited to the first ${PREVIEW_LINE_LIMIT.toLocaleString()} lines. Use a dedicated source-control tool for the complete patch.`}
          </div>
        )}

        <div className="repository-diff-body">
          {!result && !error ? (
            <div className="lt-git-diff-modal-6">Loading diff...</div>
          ) : error ? (
            <div role="alert" className="lt-git-diff-modal-7">{error}</div>
          ) : result?.binary ? (
            <div className="lt-git-diff-modal-8">Binary file changed. A textual preview is not available.</div>
          ) : !result?.diff.trim() ? (
            <div className="lt-git-diff-modal-6">No textual changes are available for this file.</div>
          ) : (
            visibleLines.map((line, index) => (
              <div className={`repository-diff-line repository-diff-line--${line.kind}`} key={`${index}-${line.oldLine ?? ""}-${line.newLine ?? ""}`}>
                <span className="repository-diff-number">{line.oldLine ?? ""}</span>
                <span className="repository-diff-number">{line.newLine ?? ""}</span>
                <span className="repository-diff-code">{line.content || " "}</span>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
