import type { ReactElement } from "react";
import { render, type RenderOptions } from "@testing-library/react";
import { vi } from "vitest";
import { WorkspaceContext, type WorkspaceContextValue, type WorkspaceState } from "../context/WorkspaceContext";

export function createMockWorkspaceState(overrides?: Partial<WorkspaceState>): WorkspaceState {
  return {
    screen: "app",
    view: "pulse",
    currentWorkspace: {
      path: "/test/workspace",
      name: "test-workspace",
      kit_version: "0.1.0",
      health: "ok",
      diagnostics: [],
      branch: "main",
      is_clean: true,
      milestone_count: 0,
      task_count: 0,
      active_milestone: null,
      project_kit_version: "0.1.0",
      bundled_kit_version: "0.1.0",
      bundled_kit_path: "/bundled/kit",
      kit_migration_status: "up-to-date",
      standard_project: null,
    },
    recentWorkspaces: [],
    gitInfo: { branch: "main", is_clean: true, current_commit: "abcdef1" },
    pulseData: null,
    roadmap: null,
    dreams: [],
    memories: [],
    skills: [],
    diagnostics: [],
    kitFeedbackNotes: [],
    projectStatistics: null,
    wikiTree: null,
    wikiPage: null,
    sessions: [],
    activeSessionId: null,
    subagentRequests: [],
    cmdkOpen: false,
    watcherActive: false,
    dataRefreshing: false,
    loading: false,
    loadingMessage: "Preparing workspace...",
    loadingPath: null,
    workspaceNotice: null,
    error: null,
    detailArtifact: null,
    showExitConfirm: false,
    showWindowCloseConfirm: false,
    toast: null,
    ...overrides,
  };
}

export function createMockWorkspaceContext(overrides?: {
  state?: Partial<WorkspaceState>;
  actions?: Partial<Omit<WorkspaceContextValue, "state" | "unreadCounts">>;
  unreadCounts?: Partial<WorkspaceContextValue["unreadCounts"]>;
}): WorkspaceContextValue {
  const a = overrides?.actions ?? {};
  return {
    state: createMockWorkspaceState(overrides?.state),
    unreadCounts: { roadmap: 0, dreams: 0, memory: 0, feedback: 0, skills: 0, ...overrides?.unreadCounts },
    openWorkspace: a.openWorkspace ?? vi.fn().mockResolvedValue(undefined),
    initializeWorkspaceKit: a.initializeWorkspaceKit ?? vi.fn().mockResolvedValue(undefined),
    takeoverStandardProject: a.takeoverStandardProject ?? vi.fn().mockResolvedValue(undefined),
    loadAllData: a.loadAllData ?? vi.fn().mockResolvedValue(undefined),
    refreshWorkspaceData: a.refreshWorkspaceData ?? vi.fn().mockResolvedValue(undefined),
    refreshRecentWorkspaces: a.refreshRecentWorkspaces ?? vi.fn().mockResolvedValue(undefined),
    clearWorkspaceSelection: a.clearWorkspaceSelection ?? vi.fn(),
    navigateTo: a.navigateTo ?? vi.fn(),
    toggleCmdk: a.toggleCmdk ?? vi.fn(),
    closeCmdk: a.closeCmdk ?? vi.fn(),
    goToPicker: a.goToPicker ?? vi.fn().mockResolvedValue(undefined),
    openDetailArtifact: a.openDetailArtifact ?? vi.fn(),
    triggerLeaveWorkspace: a.triggerLeaveWorkspace ?? vi.fn(),
    cancelLeaveWorkspace: a.cancelLeaveWorkspace ?? vi.fn(),
    approveMilestone: a.approveMilestone ?? vi.fn().mockResolvedValue(undefined),
    reorderMilestones: a.reorderMilestones ?? vi.fn().mockResolvedValue(undefined),
    createSession: a.createSession ?? vi.fn().mockResolvedValue("test-session-id"),
    closeSession: a.closeSession ?? vi.fn().mockResolvedValue(undefined),
    refreshSessions: a.refreshSessions ?? vi.fn().mockResolvedValue(undefined),
    refreshSubagents: a.refreshSubagents ?? vi.fn().mockResolvedValue(undefined),
    setActiveSession: a.setActiveSession ?? vi.fn(),
    setSessions: a.setSessions ?? vi.fn(),
    setShowWindowCloseConfirm: a.setShowWindowCloseConfirm ?? vi.fn(),
    setWorkspaceNotice: a.setWorkspaceNotice ?? vi.fn(),
    setWikiPage: a.setWikiPage ?? vi.fn(),
    setWikiTree: a.setWikiTree ?? vi.fn(),
    showToast: a.showToast ?? vi.fn(),
  };
}

export function renderWithWorkspace(
  ui: ReactElement,
  options?: {
    context?: Partial<WorkspaceContextValue>;
    state?: Partial<WorkspaceState>;
    renderOptions?: Omit<RenderOptions, "wrapper">;
  },
) {
  const value: WorkspaceContextValue = {
    ...createMockWorkspaceContext({ state: options?.state }),
    ...options?.context,
  };

  return {
    ...render(<WorkspaceContext.Provider value={value}>{ui}</WorkspaceContext.Provider>, options?.renderOptions),
    context: value,
  };
}
