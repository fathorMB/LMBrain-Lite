import "./ArtifactDetailModal.css";
import { Icon } from "../Shared/Icon";
import { useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { useDialog } from "../../hooks/useDialog";
import { parseMarkdown } from "../../lib/commands";
import { MarkdownRenderer } from "../../lib/markdown";

export function ArtifactDetailModal() {
  const { state, openDetailArtifact } = useWorkspace();
  const [content, setContent] = useState<string>("");
  const [loadedPath, setLoadedPath] = useState<string>("");
  const [error, setError] = useState<string | null>(null);

  const artifact = state.detailArtifact;
  const path = artifact?.path;
  const activeError = loadedPath === path ? error : null;
  const loading = path ? path !== loadedPath && !activeError : false;

  const { dialogRef, handleKeyDown } = useDialog<HTMLDivElement>({
    isOpen: Boolean(artifact && path),
    onClose: () => openDetailArtifact(null),
  });

  useEffect(() => {
    if (!path) return;

    let cancelled = false;
    parseMarkdown(path)
      .then((parsedDoc) => {
        if (cancelled) return;
        setError(null);
        setContent(parsedDoc.body);
        setLoadedPath(path);
      })
      .catch((err) => {
        if (cancelled) return;
        setError(typeof err === "string" ? err : "Failed to load artifact content");
        setLoadedPath(path);
      });
    return () => {
      cancelled = true;
    };
  }, [path]);

  if (!artifact || !path) return null;

  return (
    <div
      role="presentation"
      onKeyDown={handleKeyDown}
      className="lt-artifact-detail-modal-1"
      onClick={() => openDetailArtifact(null)}
    >
      {/* eslint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-noninteractive-element-interactions */}
      <div
        ref={dialogRef}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-label={`Detail for ${artifact.title}`}
        className="lt-artifact-detail-modal-2"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div
          className="lt-artifact-detail-modal-3"
        >
          <div className="lt-artifact-detail-modal-4">
            <h2 className="lt-artifact-detail-modal-5">
              {artifact.title}
            </h2>
            <span className="lt-artifact-detail-modal-6">
              {artifact.path}
            </span>
          </div>
          <button
            type="button"
            onClick={() => openDetailArtifact(null)}
            aria-label="Close modal"
            className="lt-artifact-detail-modal-7"
            onMouseEnter={(e) => {
              e.currentTarget.style.color = "#fff";
              e.currentTarget.style.background = "rgba(255,255,255,0.06)";
            }}
            onMouseLeave={(e) => {
              e.currentTarget.style.color = "var(--muted)";
              e.currentTarget.style.background = "transparent";
            }}
          >
            <Icon name="close" size={20} />
          </button>
        </div>

        {/* Content body */}
        <div className="lt-artifact-detail-modal-8">
          {loading ? (
            <div className="lt-artifact-detail-modal-9">
              Loading content...
            </div>
          ) : activeError ? (
            <div className="lt-artifact-detail-modal-10">{activeError}</div>
          ) : (
            <MarkdownRenderer content={content} />
          )}
        </div>

        {/* Footer */}
        <div
          className="lt-artifact-detail-modal-11"
        >
          <div>
            <button
              type="button"
              onClick={() => openDetailArtifact(null)}
              className="lt-artifact-detail-modal-12"
              onMouseEnter={(e) => (e.currentTarget.style.background = "rgba(255,255,255,0.1)")}
              onMouseLeave={(e) => (e.currentTarget.style.background = "rgba(255,255,255,0.06)")}
            >
              Close
            </button>
          </div>
          <span className="lt-artifact-detail-modal-13">
            Read-only · approval and lifecycle status actions are unavailable in the app
          </span>
        </div>
      </div>
    </div>
  );
}
