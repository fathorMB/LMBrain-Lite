import { useEffect, useRef, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import type { AppView } from "../../types";
import { Icon } from "../Shared/Icon";

const TITLES: Record<AppView, [string, string]> = {
  pulse: ["Pulse", "Computed from .lmbrain-lite — nothing to keep in sync"],
  sessions: ["Sessions", "Interactive agent terminals · you start every one"],
  wiki: ["Wiki", "knowledge/, milestones/, skills/ and root documents"],
  memory: ["Project Memory", "Evidence-backed facts about inspected external repositories · read-only"],
  graph: ["Graph", "Every project document and how they link · templates and generated files excluded"],
  roadmap: ["Roadmap", "Approve and order milestones · the agent does the rest"],
  insights: ["Insights", "How the work is going over time, from the log · every number says what it rests on"],
  dreams: ["Dream Journal", "Tentative observations from invited dreaming sessions"],
  feedback: ["Kit Feedback", "What the agent noticed about LMBrain Lite itself"],
  design: ["Design", "Operator-loaded HTML mockups"],
  browser: ["Browser", "The agent's Chromium, mirrored live · read-only"],
  mcp: ["MCP", "lmbrain-lite-mcp registration and harness manifest"],
  repository: ["Repository", "Working tree, commits, GitHub"],
  environment: ["Environment", "Harness manifest, approval, and drift for this workspace"],
  skills: ["Skills", "Runbooks the agent reads · never executed by the app"],
  harnesses: ["Settings", "Machine-local preferences · nothing here is written into the kit"],
  settings: ["Settings", "Machine-local preferences · nothing here is written into the kit"],
};

export function TopBar({ onViewReload }: { onViewReload: () => void }) {
  const { state, toggleCmdk, refreshWorkspaceData, refreshSessions } = useWorkspace();
  const { gitInfo, watcherActive, dataRefreshing } = state;
  const [refreshStatus, setRefreshStatus] = useState<"idle" | "refreshing" | "success" | "error">("idle");
  const feedbackTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [title, subtitle] = TITLES[state.view] ?? TITLES.pulse;
  const runningHosts = new Set(state.sessions.filter((s) => s.status === "running").map((s) => s.host));

  useEffect(
    () => () => {
      if (feedbackTimeoutRef.current) clearTimeout(feedbackTimeoutRef.current);
    },
    [],
  );

  const handleRefresh = async () => {
    if (refreshStatus === "refreshing") return;
    if (feedbackTimeoutRef.current) clearTimeout(feedbackTimeoutRef.current);
    setRefreshStatus("refreshing");
    try {
      await refreshWorkspaceData();
      if (state.view === "sessions") {
        await refreshSessions();
      } else {
        onViewReload();
      }
      setRefreshStatus("success");
      feedbackTimeoutRef.current = setTimeout(() => setRefreshStatus("idle"), 1800);
    } catch (error) {
      console.error("Failed to refresh current view:", error);
      setRefreshStatus("error");
    }
  };

  return (
    <header className="lt-top">
      <div>
        <h2>{title}</h2>
        <div className="lt-top-sub">{subtitle}</div>
      </div>
      <div className="lt-top-right">
        {refreshStatus === "success" && (
          <span role="status" style={{ fontSize: 11.5, color: "var(--good)" }}>
            Updated
          </span>
        )}
        {dataRefreshing && refreshStatus !== "refreshing" && (
          <span role="status" style={{ fontSize: 11.5, color: "var(--dim)" }}>
            Syncing…
          </span>
        )}
        {refreshStatus === "error" && (
          <span role="alert" style={{ fontSize: 11.5, color: "var(--crit)" }}>
            Refresh failed
          </span>
        )}
        <button
          type="button"
          className="lt-search"
          aria-label="Search the brain (Command/Ctrl + K)"
          onClick={toggleCmdk}
        >
          <Icon name="search" size={13} />
          Search the brain
          <kbd>Ctrl K</kbd>
        </button>
        {gitInfo?.branch && (
          <span className="lt-chip lt-chip--mono" title="Current branch">
            <Icon name="branch" size={12} />
            {gitInfo.branch}
          </span>
        )}
        <span className="lt-chip" title={watcherActive ? "File watcher active" : "File watcher inactive"}>
          <span className={`lt-dot${watcherActive ? " lt-dot--pulse" : " lt-dot--idle"}`} />
          {watcherActive ? "Watching" : "Not watching"}
        </span>
        <span className="lt-chip" title="Running sessions">
          <span className={`lt-dot${runningHosts.size ? "" : " lt-dot--idle"}`} />
          {runningHosts.size ? `${state.sessions.filter((s) => s.status === "running").length} running` : "No sessions"}
        </span>
        <button
          type="button"
          className="lt-btn lt-btn--ghost lt-btn--icon"
          aria-label={refreshStatus === "error" ? "Refresh failed. Retry current view" : "Refresh current view"}
          title="Refresh current view"
          disabled={refreshStatus === "refreshing"}
          onClick={() => void handleRefresh()}
        >
          <Icon name="refresh" size={14} className={refreshStatus === "refreshing" ? "lmbrain-loading-spinner" : undefined} />
        </button>
      </div>
    </header>
  );
}
