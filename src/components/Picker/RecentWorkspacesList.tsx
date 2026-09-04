import type { WorkspaceSummary } from "../../types";

export interface RecentWorkspacesListProps {
  recentItems: WorkspaceSummary[];
  onOpenRecent: (path: string) => void;
  onRemoveRecent: (path: string) => void;
}

/** The backend already caps the list at five; the layout keeps the button above it visible regardless. */
export function RecentWorkspacesList({ recentItems, onOpenRecent, onRemoveRecent }: RecentWorkspacesListProps) {
  return (
    <div>
      <div className="lt-eyebrow" style={{ margin: "6px 0 8px" }}>
        Recent · last {Math.min(5, recentItems.length) || 5}
      </div>
      <div className="lt-recent">
        {recentItems.length === 0 && <div className="lt-empty">No recent workspaces yet.</div>}
        {recentItems.map((item) => (
          <div
            key={item.path}
            role="button"
            tabIndex={0}
            className="lt-recent-row"
            aria-label={`Open recent workspace ${item.name} at ${item.path}`}
            onClick={() => onOpenRecent(item.path)}
            onKeyDown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                onOpenRecent(item.path);
              }
            }}
          >
            <span className={`lt-h${item.health === "warn" ? " lt-h--warn" : item.health === "none" ? " lt-h--none" : ""}`} />
            <div style={{ minWidth: 0 }}>
              <div className="lt-n">{item.name}</div>
              <div className="lt-p" title={item.path}>
                {item.path}
              </div>
            </div>
            <span className="lt-when">{item.last_opened}</span>
            <button
              type="button"
              className="lt-x"
              title="Remove from recent"
              aria-label={`Remove ${item.name} from recent workspaces`}
              onClick={(e) => {
                e.stopPropagation();
                onRemoveRecent(item.path);
              }}
            >
              ×
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
