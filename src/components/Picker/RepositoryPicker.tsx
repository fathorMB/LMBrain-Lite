import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { useWorkspace } from "../../hooks/useWorkspace";
import { listRecentWorkspaces, removeRecentWorkspace } from "../../lib/commands";
import type { WorkspaceSummary } from "../../types";
import { Icon } from "../Shared/Icon";
import { WorkspacePreview } from "./WorkspacePreview";
import { RecentWorkspacesList } from "./RecentWorkspacesList";
import "./picker.css";

export function RepositoryPicker() {
  const { state, openWorkspace, showToast } = useWorkspace();
  const [recentItems, setRecentItems] = useState<WorkspaceSummary[]>(state.recentWorkspaces);
  const [appVersion, setAppVersion] = useState<string | null>(null);

  useEffect(() => {
    listRecentWorkspaces().then(setRecentItems).catch(() => {});
    getVersion()
      .then(setAppVersion)
      .catch(() => setAppVersion(null));
  }, []);

  const handleOpenWorkspace = async () => {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const selected = await open({ directory: true, multiple: false, title: "Choose a repository folder" });
      if (selected) {
        await openWorkspace(selected as string);
      }
    } catch (err) {
      console.error("Failed to open folder picker:", err);
    }
  };

  const handleRemoveRecent = async (path: string) => {
    try {
      await removeRecentWorkspace(path);
      const next = await listRecentWorkspaces();
      setRecentItems(next);
      showToast("Removed from recent.");
    } catch (err) {
      console.error("Failed to remove recent workspace:", err);
    }
  };

  return (
    <div className="lt-picker">
      <div className="lt-picker-box">
        <div className="lt-picker-left">
          <div className="lt-brand" style={{ paddingBottom: 6 }}>
            <svg viewBox="0 0 32 32" fill="none" stroke="#22D3EE" strokeWidth="1.6" strokeLinejoin="round" aria-hidden="true">
              <path d="M16 3 L28 9.5 V22.5 L16 29 L4 22.5 V9.5 Z" />
              <path d="M16 3 V29 M4 9.5 L28 22.5 M28 9.5 L4 22.5" opacity=".45" />
              <circle cx="16" cy="16" r="3.2" fill="#22D3EE" stroke="none" />
            </svg>
            <div>
              <h1>
                LMBrain <span>Lite</span>
              </h1>
              <small>Open a repository</small>
            </div>
          </div>
          <button type="button" className="lt-btn lt-btn--primary" onClick={() => void handleOpenWorkspace()}>
            <Icon name="folder" size={15} />
            Choose repository folder…
          </button>
          <RecentWorkspacesList
            recentItems={recentItems}
            onOpenRecent={(path) => void openWorkspace(path)}
            onRemoveRecent={(path) => void handleRemoveRecent(path)}
          />
          <div className="lt-dim" style={{ fontSize: 11.5, marginTop: "auto" }}>
            Older workspaces stay remembered. Remove one and the next one shows up.
          </div>
        </div>
        <div className="lt-picker-right">
          <WorkspacePreview appVersion={appVersion} />
        </div>
      </div>

      {state.loading && (
        <div role="status" aria-live="polite" aria-label="Preparing workspace" className="lt-loading">
          <div className="lt-loading-box">
            <Icon name="hex" size={34} className="lmbrain-loading-spinner" style={{ color: "var(--cyan)" }} />
            <div style={{ marginTop: 14, fontSize: 18, fontWeight: 800 }}>Preparing project brain</div>
            <div className="lt-muted" style={{ marginTop: 8, fontSize: 13 }}>
              {state.loadingMessage}
            </div>
            {state.loadingPath && (
              <div className="lt-dim lt-mono truncate" style={{ marginTop: 12, fontSize: 11 }} title={state.loadingPath}>
                {state.loadingPath}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
