import { useEffect, useRef, useState } from "react";
import { useMcpStatus } from "../../hooks/useMcpStatus";
import { useWorkspace } from "../../hooks/useWorkspace";
import type { AppView } from "../../types";
import { Icon } from "../Shared/Icon";
import { McpChip } from "./McpChip";

const TITLES: Record<AppView, [string, string]> = {
  pulse: ["Pulse", "Computed from .lmbrain-lite — nothing to keep in sync"],
  wiki: ["Wiki", "knowledge/, milestones/, skills/ and root documents"],
  memory: ["Project Memory", "Evidence-backed facts about inspected external repositories · read-only"],
  roadmap: ["Roadmap", "Approve and order milestones · the agent does the rest"],
  "code-analysis": ["Code analysis", "How the code grows, where the risk is, and what the lead says about it"],
  insights: ["Insights", "How the work is going over time, from the log · every number says what it rests on"],
  dreams: ["Dream Journal", "Tentative observations from invited dreaming sessions"],
  feedback: ["Kit Feedback", "What the agent noticed about LMBrain Lite itself"],
  design: ["Design", "Live HTML mockups, device frames and Compare"],
  "visual-review": ["Visual review", "Captures, references, annotations and the operator verdict"],
  "look-board": ["Look board", "Art direction, references, approved looks and defect classes"],
  scenes: ["Scenes", "Test scenes and labs · launch them and see their captures"],
  performance: ["Performance", "Budgets and the measured values over the milestones"],
  assets: ["Assets", "Prompts, budgets, licences, costs and the operator verdict"],
  mcp: ["MCP", "Live hosts, the tools of the sidecar, other servers and the harness manifest"],
  repository: ["Repository", "Working tree, commits, GitHub"],
  environment: ["Environment", "The toolchain, the Code Index and the harness manifest"],
  skills: ["Skills", "Procedures that the lead reads · the app never runs them"],
  harnesses: ["Settings", "Machine-local preferences · nothing here is written into the kit"],
  settings: ["Settings", "Machine-local preferences · nothing here is written into the kit"],
};

export function TopBar({ onViewReload }: { onViewReload: () => void }) {
  const { state, toggleCmdk, refreshWorkspaceData, navigateTo } = useWorkspace();
  const { status: mcpStatus, now: mcpNow, reload: reloadMcpStatus } = useMcpStatus();
  const { gitInfo, watcherActive, dataRefreshing } = state;
  const [refreshStatus, setRefreshStatus] = useState<"idle" | "refreshing" | "success" | "error">("idle");
  const feedbackTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [title, subtitle] = TITLES[state.view] ?? TITLES.pulse;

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
      // The refresh also checks the MCP registration again (#32).
      await Promise.all([refreshWorkspaceData(), reloadMcpStatus()]);
      onViewReload();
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
        <McpChip status={mcpStatus} now={mcpNow} onOpen={() => navigateTo("mcp")} />
        <span className="lt-chip" title={watcherActive ? "File watcher active" : "File watcher inactive"}>
          <span className={`lt-dot${watcherActive ? " lt-dot--pulse" : " lt-dot--idle"}`} />
          {watcherActive ? "Watching" : "Not watching"}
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
