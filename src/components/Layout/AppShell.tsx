import { lazy, Suspense, useEffect, useState } from "react";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";
import { DotGrid } from "./DotGrid";
import { TitleBar } from "./TitleBar";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getUpdateSettings } from "../../lib/commands";
import { check as checkForUpdates } from "../../lib/updates";
import { Icon } from "../Shared/Icon";
import "./shell.css";

const RepositoryPicker = lazy(() =>
  import("../Picker/RepositoryPicker").then((m) => ({ default: m.RepositoryPicker })),
);
const ProjectPulse = lazy(() => import("../Pulse/ProjectPulse").then((m) => ({ default: m.ProjectPulse })));
const WikiView = lazy(() => import("../Wiki/WikiView").then((m) => ({ default: m.WikiView })));
const MemoryView = lazy(() => import("../Memory/MemoryView").then((m) => ({ default: m.MemoryView })));
const GraphView = lazy(() => import("../Graph/GraphView").then((m) => ({ default: m.GraphView })));
const RoadmapView = lazy(() => import("../Roadmap/RoadmapView").then((m) => ({ default: m.RoadmapView })));
const DreamsView = lazy(() => import("../Dreams/DreamsView").then((m) => ({ default: m.DreamsView })));
const FeedbackView = lazy(() => import("../Feedback/FeedbackView").then((m) => ({ default: m.FeedbackView })));
const McpView = lazy(() => import("../Mcp/McpView").then((m) => ({ default: m.McpView })));
const RepositoryView = lazy(() =>
  import("../Repository/RepositoryView").then((m) => ({ default: m.RepositoryView })),
);
const EnvironmentView = lazy(() =>
  import("../Environment/EnvironmentView").then((m) => ({ default: m.EnvironmentView })),
);
const SkillsView = lazy(() => import("../Skills/SkillsView").then((m) => ({ default: m.SkillsView })));
const DesignView = lazy(() => import("../Design/DesignView").then((m) => ({ default: m.DesignView })));
const BrowserView = lazy(() => import("../Browser/BrowserView").then((m) => ({ default: m.BrowserView })));
const InsightsView = lazy(() => import("../Insights/InsightsView").then((m) => ({ default: m.InsightsView })));
const SettingsView = lazy(() => import("../Settings/SettingsView").then((m) => ({ default: m.SettingsView })));
const SessionsView = lazy(() => import("../Sessions/SessionsView").then((m) => ({ default: m.SessionsView })));
const CommandPalette = lazy(() => import("../CommandPalette").then((m) => ({ default: m.CommandPalette })));
const ArtifactDetailModal = lazy(() =>
  import("./ArtifactDetailModal").then((m) => ({ default: m.ArtifactDetailModal })),
);
const LeaveWorkspaceModal = lazy(() =>
  import("./LeaveWorkspaceModal").then((m) => ({ default: m.LeaveWorkspaceModal })),
);
const WindowCloseConfirmModal = lazy(() =>
  import("./WindowCloseConfirmModal").then((m) => ({ default: m.WindowCloseConfirmModal })),
);

/** Views that own their own scrolling and want the full content area. */
const FULL_BLEED = new Set(["wiki", "memory", "graph", "repository", "environment", "settings", "harnesses", "design", "dreams", "feedback", "skills"]);

export function AppShell() {
  const { state, setWorkspaceNotice } = useWorkspace();

  // After the window is up, never before: a hung request must not delay start-up.
  useEffect(() => {
    getUpdateSettings()
      .then((settings) => {
        if (settings.check_on_launch) void checkForUpdates();
      })
      .catch(() => {
        // Not running under Tauri, or preferences unreadable: no automatic check.
      });
  }, []);
  const [viewRefreshRevision, setViewRefreshRevision] = useState(0);
  const [sessionsLoaded, setSessionsLoaded] = useState(state.view === "sessions");
  if (state.view === "sessions" && !sessionsLoaded) {
    setSessionsLoaded(true);
  }

  if (state.screen === "picker") {
    return (
      <>
        <DotGrid />
        <div className="lt-frame">
          <TitleBar />
          <Suspense fallback={null}>
            <RepositoryPicker />
          </Suspense>
        </div>
        <Toast />
      </>
    );
  }

  const renderView = () => {
    switch (state.view) {
      case "pulse":
        return <ProjectPulse />;
      case "sessions":
        return null;
      case "wiki":
        return <WikiView />;
      case "memory":
        return <MemoryView />;
      case "graph":
        return <GraphView />;
      case "roadmap":
        return <RoadmapView />;
      case "insights":
        return <InsightsView />;
      case "dreams":
        return <DreamsView />;
      case "feedback":
        return <FeedbackView />;
      case "mcp":
        return <McpView />;
      case "repository":
        return <RepositoryView />;
      case "environment":
        return <EnvironmentView />;
      case "skills":
        return <SkillsView />;
      case "design":
        return <DesignView />;
      case "browser":
        return <BrowserView />;
      case "harnesses":
        return <SettingsView initialTab="harnesses" />;
      case "settings":
        return <SettingsView />;
      default:
        return <ProjectPulse />;
    }
  };

  const full = FULL_BLEED.has(state.view);

  return (
    <>
      <DotGrid />
      <div className="lt-frame">
      <TitleBar />
      <div className="lt-app">
        <Sidebar />
        <main className="lt-main">
          <TopBar onViewReload={() => setViewRefreshRevision((revision) => revision + 1)} />
          {state.workspaceNotice && (
            <div role="alert" className="lt-notice">
              <Icon name="warning" size={15} />
              <span style={{ flex: 1 }}>{state.workspaceNotice}</span>
              <button
                type="button"
                className="lt-btn lt-btn--ghost lt-btn--icon"
                aria-label="Dismiss workspace warning"
                onClick={() => setWorkspaceNotice(null)}
              >
                <Icon name="close" size={13} />
              </button>
            </div>
          )}
          <div style={{ flex: 1, minHeight: 0, position: "relative", display: "flex", flexDirection: "column" }}>
            <div
              key={`${state.view}-${viewRefreshRevision}`}
              className={`lt-content lt-page${full ? " lt-content--full" : ""}`}
              style={{ display: state.view === "sessions" ? "none" : undefined }}
            >
              <Suspense fallback={null}>{renderView()}</Suspense>
            </div>
            <div
              style={{
                position: "absolute",
                inset: 0,
                display: state.currentWorkspace && state.view === "sessions" ? "block" : "none",
              }}
            >
              {sessionsLoaded && (
                <Suspense fallback={null}>
                  <SessionsView active={state.view === "sessions"} />
                </Suspense>
              )}
            </div>
          </div>
        </main>

        {state.cmdkOpen && (
          <Suspense fallback={null}>
            <CommandPalette />
          </Suspense>
        )}
        {state.detailArtifact && (
          <Suspense fallback={null}>
            <ArtifactDetailModal key={state.detailArtifact.path} />
          </Suspense>
        )}
        {state.showExitConfirm && (
          <Suspense fallback={null}>
            <LeaveWorkspaceModal />
          </Suspense>
        )}
        {state.showWindowCloseConfirm && (
          <Suspense fallback={null}>
            <WindowCloseConfirmModal />
          </Suspense>
        )}
      </div>
      </div>
      <Toast />
    </>
  );
}

function Toast() {
  const { state } = useWorkspace();
  return (
    <div className={`lt-toast${state.toast ? " lt-toast--show" : ""}`} role="status" aria-live="polite">
      {state.toast}
    </div>
  );
}
