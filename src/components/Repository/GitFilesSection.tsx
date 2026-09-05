import "./GitFilesSection.css";
import { Icon } from "../Shared/Icon";
import type { GitDetails, GitFile, GitWorktree } from "../../types";

export interface GitFilesSectionProps {
  gitDetails: GitDetails | null;
  worktrees: GitWorktree[];
  effectiveScope: string;
  onScopeChange: (scope: string) => void;
  onSelectFile: (file: GitFile) => void;
}

export function GitFilesSection({
  gitDetails,
  worktrees,
  effectiveScope,
  onScopeChange,
  onSelectFile,
}: GitFilesSectionProps) {
  const scopedWorktree = worktrees.find((worktree) => worktree.name === effectiveScope) ?? null;
  const scopedFiles = scopedWorktree
    ? scopedWorktree.details?.files ?? []
    : gitDetails?.files ?? [];

  return (
    <div
      className={["repository-card", "lt-git-files-section-1"].filter(Boolean).join(" ")}

    >
      <div className="lt-git-files-section-2">
        <h2
          className="lt-git-files-section-3"
        >
          <Icon name="edit_document" size={18} className="lt-git-files-section-4"  />
          Changed Files
        </h2>
        <div className="lt-git-files-section-5">
          {worktrees.length > 0 && (
            <select
              className={["app-select", "lt-git-files-section-6"].filter(Boolean).join(" ")}
              aria-label="Changed files scope"
              value={effectiveScope}
              onChange={(event) => onScopeChange(event.target.value)}

            >
              <option value="">main worktree</option>
              {worktrees
                .filter((worktree) => !worktree.prunable)
                .map((worktree) => (
                  <option key={worktree.name} value={worktree.name}>
                    {worktree.branch ?? worktree.name}
                  </option>
                ))}
            </select>
          )}
          {gitDetails && (
            <span
              className="lt-git-files-section-7"
            >
              {scopedFiles.length} changes
            </span>
          )}
        </div>
      </div>

      <div className="repository-file-list">
        {gitDetails && scopedFiles.length === 0 && (
          <div
            className="lt-git-files-section-8"
          >
            <Icon name="check_circle" size={32}
              className="lt-git-files-section-9"
             />
            Working directory clean.
          </div>
        )}

        {gitDetails &&
          scopedFiles.map((file) => (
            <button
              type="button"
              key={`${effectiveScope}:${file.diff_target}:${file.path}`}
              className={["repository-file-row", "lt-git-files-section-10"].filter(Boolean).join(" ")}
              aria-label={`View diff for ${file.path}, status ${file.status}, ${file.diff_target}`}
              onClick={() => onSelectFile(file)}

            >
              <div className="repository-file-copy">
                <div
                  className={["repository-ellipsis", "lt-git-files-section-11"].filter(Boolean).join(" ")}
                  title={file.path}

                >
                  {file.path}
                </div>
                {file.original_path && (
                  <div
                    className={["repository-ellipsis", "lt-git-files-section-12"].filter(Boolean).join(" ")}
                    title={file.original_path}

                  >
                    renamed from: {file.original_path}
                  </div>
                )}
              </div>

              <span
                className={`lt-git-files-section-13 lt-file-status lt-file-status--${file.status}`}
              >
                {file.status}
              </span>
            </button>
          ))}
      </div>
    </div>
  );
}
