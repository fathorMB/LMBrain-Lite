import {
  createContext,
  useCallback,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { listen } from "@tauri-apps/api/event";
import type {
  AgentHost,
  AppView,
  ClaudeModel,
  DetailArtifact,
  Dream,
  ProjectMemory,
  FileEvent,
  GitInfo,
  KitDiagnostic,
  KitFeedbackNote,
  ModelRoute,
  ProjectStatistics,
  PulseData,
  Roadmap,
  SessionInfo,
  Skill,
  SubagentRequest,
  WikiPage,
  WikiTree,
  WorkspaceInfo,
  WorkspaceSummary,
} from "../types";
import * as commands from "../lib/commands";
import { createTrailingRefreshCoordinator } from "../lib/refreshCoordinator";
import {
  collectPageItems,
  countAllUnread,
  isUnreadPage,
  loadReadState,
  markItemsRead,
  saveReadState,
  seedAllRead,
  type PageItems,
  type ReadState,
  type UnreadPage,
  type UnreadSource,
} from "../lib/unreadState";

export interface WorkspaceState {
  screen: "picker" | "app";
  view: AppView;
  currentWorkspace: WorkspaceInfo | null;
  recentWorkspaces: WorkspaceSummary[];
  gitInfo: GitInfo | null;
  pulseData: PulseData | null;
  roadmap: Roadmap | null;
  dreams: Dream[];
  memories: ProjectMemory[];
  skills: Skill[];
  diagnostics: KitDiagnostic[];
  kitFeedbackNotes: KitFeedbackNote[];
  projectStatistics: ProjectStatistics | null;
  wikiTree: WikiTree | null;
  wikiPage: WikiPage | null;
  sessions: SessionInfo[];
  activeSessionId: string | null;
  /** The lead's sub-agent requests (#17), refreshed with the rest of the kit. */
  subagentRequests: SubagentRequest[];
  cmdkOpen: boolean;
  watcherActive: boolean;
  dataRefreshing: boolean;
  loading: boolean;
  loadingMessage: string;
  loadingPath: string | null;
  workspaceNotice: string | null;
  error: string | null;
  detailArtifact: DetailArtifact | null;
  showExitConfirm: boolean;
  showWindowCloseConfirm: boolean;
  toast: string | null;
}

export type Action =
  | { type: "MERGE_DATA"; data: Partial<WorkspaceState> }
  | { type: "SET_SCREEN"; screen: "picker" | "app" }
  | { type: "SET_VIEW"; view: AppView }
  | { type: "SET_WORKSPACE"; info: WorkspaceInfo | null }
  | { type: "SET_RECENT"; workspaces: WorkspaceSummary[] }
  | { type: "SET_GIT_INFO"; info: GitInfo }
  | { type: "SET_WIKI_TREE"; tree: WikiTree }
  | { type: "SET_WIKI_PAGE"; page: WikiPage | null }
  | { type: "SET_CMDK"; open: boolean }
  | { type: "SET_WATCHER"; active: boolean }
  | { type: "SET_DATA_REFRESHING"; refreshing: boolean }
  | { type: "SET_LOADING"; loading: boolean; message?: string; path?: string | null }
  | { type: "SET_WORKSPACE_NOTICE"; notice: string | null }
  | { type: "SET_ERROR"; error: string | null }
  | { type: "SET_DETAIL_ARTIFACT"; artifact: DetailArtifact | null }
  | { type: "SET_EXIT_CONFIRM"; show: boolean }
  | { type: "SET_WINDOW_CLOSE_CONFIRM"; show: boolean }
  | { type: "SET_TOAST"; toast: string | null }
  | { type: "SET_SESSIONS"; sessions: SessionInfo[] }
  | { type: "ADD_SESSION"; session: SessionInfo }
  | { type: "UPDATE_SESSION"; id: string; patch: Partial<SessionInfo> }
  | { type: "REMOVE_SESSION"; id: string }
  | { type: "SET_ACTIVE_SESSION"; id: string | null }
  | { type: "CLEAR_SESSIONS" };

const initialState: WorkspaceState = {
  screen: "picker",
  view: "pulse",
  currentWorkspace: null,
  recentWorkspaces: [],
  gitInfo: null,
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
};

// ─── Session reducer (exported for testing) ───────────────────────
export interface SessionState {
  sessions: SessionInfo[];
  activeSessionId: string | null;
}

export type SessionAction =
  | { type: "SET_SESSIONS"; sessions: SessionInfo[] }
  | { type: "ADD_SESSION"; session: SessionInfo }
  | { type: "UPDATE_SESSION"; id: string; patch: Partial<SessionInfo> }
  | { type: "REMOVE_SESSION"; id: string }
  | { type: "SET_ACTIVE_SESSION"; id: string | null }
  | { type: "CLEAR_SESSIONS" };

// eslint-disable-next-line react-refresh/only-export-components
export function sessionReducer(state: SessionState, action: SessionAction): SessionState {
  switch (action.type) {
    case "SET_SESSIONS": {
      const activeExists =
        state.activeSessionId && action.sessions.some((s) => s.id === state.activeSessionId);
      return {
        ...state,
        sessions: action.sessions,
        activeSessionId: activeExists ? state.activeSessionId : (action.sessions[0]?.id ?? null),
      };
    }
    case "ADD_SESSION":
      return { ...state, sessions: [...state.sessions, action.session], activeSessionId: action.session.id };
    case "UPDATE_SESSION":
      return {
        ...state,
        sessions: state.sessions.map((session) =>
          session.id === action.id ? { ...session, ...action.patch } : session,
        ),
      };
    case "REMOVE_SESSION": {
      const remaining = state.sessions.filter((s) => s.id !== action.id);
      const idx = state.sessions.findIndex((s) => s.id === action.id);
      const nextActive =
        state.activeSessionId === action.id
          ? remaining.length > 0
            ? (remaining[Math.max(0, idx - 1)]?.id ?? null)
            : null
          : state.activeSessionId;
      return { ...state, sessions: remaining, activeSessionId: nextActive };
    }
    case "SET_ACTIVE_SESSION":
      return { ...state, activeSessionId: action.id };
    case "CLEAR_SESSIONS":
      return { ...state, sessions: [], activeSessionId: null };
  }
}

async function fetchKitFeedbackNotes(): Promise<KitFeedbackNote[]> {
  try {
    const report = await commands.getKitFeedback();
    return Array.isArray(report?.notes) ? report.notes : [];
  } catch {
    return [];
  }
}

function reducer(state: WorkspaceState, action: Action): WorkspaceState {
  switch (action.type) {
    case "MERGE_DATA":
      return { ...state, ...action.data };
    case "SET_SCREEN":
      return { ...state, screen: action.screen };
    case "SET_VIEW":
      return { ...state, view: action.view };
    case "SET_WORKSPACE":
      return { ...state, currentWorkspace: action.info };
    case "SET_RECENT":
      return { ...state, recentWorkspaces: action.workspaces };
    case "SET_GIT_INFO":
      return { ...state, gitInfo: action.info };
    case "SET_WIKI_TREE":
      return { ...state, wikiTree: action.tree };
    case "SET_WIKI_PAGE":
      return { ...state, wikiPage: action.page };
    case "SET_CMDK":
      return { ...state, cmdkOpen: action.open };
    case "SET_WATCHER":
      return { ...state, watcherActive: action.active };
    case "SET_DATA_REFRESHING":
      return { ...state, dataRefreshing: action.refreshing };
    case "SET_LOADING":
      return {
        ...state,
        loading: action.loading,
        loadingMessage: action.message ?? state.loadingMessage,
        loadingPath: action.loading ? (action.path ?? state.loadingPath) : null,
      };
    case "SET_WORKSPACE_NOTICE":
      return { ...state, workspaceNotice: action.notice };
    case "SET_ERROR":
      return { ...state, error: action.error };
    case "SET_DETAIL_ARTIFACT":
      return { ...state, detailArtifact: action.artifact };
    case "SET_EXIT_CONFIRM":
      return { ...state, showExitConfirm: action.show };
    case "SET_WINDOW_CLOSE_CONFIRM":
      return { ...state, showWindowCloseConfirm: action.show };
    case "SET_TOAST":
      return { ...state, toast: action.toast };
    case "SET_SESSIONS":
    case "ADD_SESSION":
    case "UPDATE_SESSION":
    case "REMOVE_SESSION":
    case "SET_ACTIVE_SESSION":
    case "CLEAR_SESSIONS":
      return { ...state, ...sessionReducer(state, action as unknown as SessionAction) };
    default:
      return state;
  }
}

export interface WorkspaceContextValue {
  state: WorkspaceState;
  unreadCounts: Record<UnreadPage, number>;
  openWorkspace: (path: string) => Promise<void>;
  initializeWorkspaceKit: (path: string) => Promise<void>;
  takeoverStandardProject: (path: string) => Promise<void>;
  loadAllData: () => Promise<void>;
  refreshWorkspaceData: () => Promise<void>;
  refreshRecentWorkspaces: () => Promise<void>;
  clearWorkspaceSelection: () => void;
  navigateTo: (view: AppView) => void;
  toggleCmdk: () => void;
  closeCmdk: () => void;
  goToPicker: () => Promise<void>;
  openDetailArtifact: (artifact: DetailArtifact | null) => void;
  triggerLeaveWorkspace: () => void;
  cancelLeaveWorkspace: () => void;
  approveMilestone: (milestoneId: string) => Promise<void>;
  reorderMilestones: (milestoneIds: string[]) => Promise<void>;
  createSession: (request: {
    host: AgentHost;
    route: ModelRoute;
    model?: string;
    claude_model?: ClaudeModel;
    label?: string;
    worktree?: string;
  }) => Promise<string>;
  closeSession: (id: string) => Promise<void>;
  refreshSessions: () => Promise<void>;
  refreshSubagents: () => Promise<void>;
  setActiveSession: (id: string | null) => void;
  setSessions: (sessions: SessionInfo[]) => void;
  setShowWindowCloseConfirm: (show: boolean) => void;
  setWorkspaceNotice: (notice: string | null) => void;
  setWikiPage: (page: WikiPage | null) => void;
  setWikiTree: (tree: WikiTree) => void;
  showToast: (message: string) => void;
}

// eslint-disable-next-line react-refresh/only-export-components
export const WorkspaceContext = createContext<WorkspaceContextValue | null>(null);

export function WorkspaceProvider({ children }: { children: ReactNode }) {
  const [state, dispatch] = useReducer(reducer, initialState);
  const dataRefreshRequestCount = useRef(0);
  const toastTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  // ─── Unread read-state (sidebar badges) ────────────────────────
  const [readState, setReadState] = useState<ReadState>({});
  const readStateRef = useRef<ReadState>({});
  const readPathRef = useRef<string | null>(null);
  const seedPendingRef = useRef(false);
  const viewRef = useRef<AppView>(initialState.view);
  const pageItemsRef = useRef<PageItems>(collectPageItems(null));

  const applyReadState = useCallback((next: ReadState, persist: boolean) => {
    if (next === readStateRef.current) return;
    readStateRef.current = next;
    setReadState(next);
    if (persist && readPathRef.current) saveReadState(readPathRef.current, next);
  }, []);

  const beginReadStateForWorkspace = useCallback(
    (path: string) => {
      const stored = loadReadState(path);
      readPathRef.current = path;
      seedPendingRef.current = stored === null;
      applyReadState(stored ?? {}, false);
    },
    [applyReadState],
  );

  const reconcileReadState = useCallback(
    (source: UnreadSource) => {
      if (!readPathRef.current) return;
      const items = collectPageItems(source);
      pageItemsRef.current = items;
      if (seedPendingRef.current) {
        seedPendingRef.current = false;
        applyReadState(seedAllRead(items), true);
        return;
      }
      const view = viewRef.current;
      if (isUnreadPage(view)) {
        applyReadState(markItemsRead(readStateRef.current, view, items[view]), true);
      }
    },
    [applyReadState],
  );

  const markPageRead = useCallback(
    (view: AppView) => {
      if (!readPathRef.current || seedPendingRef.current || !isUnreadPage(view)) return;
      const page: UnreadPage = view;
      applyReadState(markItemsRead(readStateRef.current, page, pageItemsRef.current[page]), true);
    },
    [applyReadState],
  );

  const refreshSessions = useCallback(async () => {
    const infos = await commands.sessionList();
    dispatch({ type: "SET_SESSIONS", sessions: infos });
  }, []);

  const refreshSubagents = useCallback(async () => {
    const subagentRequests = await commands.subagentList();
    dispatch({ type: "MERGE_DATA", data: { subagentRequests } });
  }, []);

  const fetchWorkspaceData = useMemo(
    () =>
      createTrailingRefreshCoordinator<Partial<WorkspaceState>>(async () => {
        const [snapshot, kitFeedbackNotes, subagentRequests] = await Promise.all([
          commands.getWorkspaceSnapshot(),
          fetchKitFeedbackNotes(),
          commands.subagentList().catch(() => [] as SubagentRequest[]),
        ]);
        return {
          kitFeedbackNotes,
          subagentRequests,
          pulseData: snapshot.pulse,
          roadmap: snapshot.roadmap,
          dreams: snapshot.dreams,
          memories: snapshot.memories,
          skills: snapshot.skills,
          diagnostics: snapshot.diagnostics,
          projectStatistics: snapshot.statistics,
        };
      }),
    [],
  );

  const toUnreadSource = (data: Partial<WorkspaceState>): UnreadSource => ({
    milestones: data.roadmap?.milestones,
    dreams: data.dreams,
    memories: data.memories,
    skills: data.skills,
    kitFeedbackNotes: data.kitFeedbackNotes,
  });

  const loadAllDataInternal = useCallback(async () => {
    dataRefreshRequestCount.current += 1;
    dispatch({ type: "SET_DATA_REFRESHING", refreshing: true });
    try {
      const data = await fetchWorkspaceData();
      dispatch({ type: "MERGE_DATA", data });
      reconcileReadState(toUnreadSource(data));
    } catch (err) {
      console.error("Failed to load data:", err);
    } finally {
      dataRefreshRequestCount.current -= 1;
      if (dataRefreshRequestCount.current === 0) {
        dispatch({ type: "SET_DATA_REFRESHING", refreshing: false });
      }
    }
  }, [fetchWorkspaceData, reconcileReadState]);

  const loadAllData = useCallback(async () => {
    await loadAllDataInternal();
  }, [loadAllDataInternal]);

  const refreshWorkspaceData = useCallback(async () => {
    const [data, gitInfo, wikiPage] = await Promise.all([
      fetchWorkspaceData(),
      commands.getGitInfo(),
      state.wikiPage ? commands.getWikiPage(state.wikiPage.path) : Promise.resolve(null),
    ]);
    dispatch({ type: "MERGE_DATA", data: { ...data, gitInfo, wikiPage } });
    reconcileReadState(toUnreadSource(data));
  }, [fetchWorkspaceData, reconcileReadState, state.wikiPage]);

  const refreshRecentWorkspaces = useCallback(async () => {
    const workspaces = await commands.listRecentWorkspaces();
    dispatch({ type: "SET_RECENT", workspaces });
  }, []);

  const pageItems = useMemo(
    () =>
      collectPageItems({
        milestones: state.roadmap?.milestones,
        dreams: state.dreams,
        memories: state.memories,
        skills: state.skills,
        kitFeedbackNotes: state.kitFeedbackNotes,
      }),
    [state.roadmap, state.dreams, state.memories, state.skills, state.kitFeedbackNotes],
  );

  useEffect(() => {
    viewRef.current = state.view;
  }, [state.view]);

  useEffect(() => {
    pageItemsRef.current = pageItems;
  }, [pageItems]);

  const unreadCounts = useMemo(() => {
    const counts = countAllUnread(pageItems, readState);
    // Milestones waiting for the operator stay badged until approved.
    const proposed = state.roadmap?.milestones.filter((m) => m.status === "proposed").length ?? 0;
    counts.roadmap = Math.max(counts.roadmap, proposed);
    return counts;
  }, [pageItems, readState, state.roadmap]);

  useEffect(() => {
    commands
      .listRecentWorkspaces()
      .then((workspaces) => dispatch({ type: "SET_RECENT", workspaces }))
      .catch(() => {});
  }, []);

  useEffect(() => {
    const unlisten = listen<FileEvent>("file-changed", () => {
      loadAllData();
    }).catch(() => () => {});
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [loadAllData, state.currentWorkspace]);

  useEffect(() => {
    const unlisten = listen<{ id: string; code: number | null }>("session-exit", (event) => {
      dispatch({
        type: "UPDATE_SESSION",
        id: event.payload.id,
        patch: { status: "exited", exit_code: event.payload.code },
      });
    }).catch(() => () => {});
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const openWorkspace = useCallback(
    async (path: string) => {
      dispatch({ type: "SET_LOADING", loading: true, message: "Validating workspace...", path });
      dispatch({ type: "SET_ERROR", error: null });
      dispatch({ type: "SET_WORKSPACE_NOTICE", notice: null });
      try {
        const info = await commands.openWorkspace(path);
        dispatch({ type: "SET_WORKSPACE", info });

        if (info.health === "none") {
          return;
        }

        beginReadStateForWorkspace(info.path ?? path);

        dispatch({ type: "SET_LOADING", loading: true, message: "Reading Git state..." });
        try {
          const gitInfo = await commands.getGitInfo();
          dispatch({ type: "SET_GIT_INFO", info: gitInfo });
        } catch {
          // Git info is optional
        }

        const workspaces = await commands.listRecentWorkspaces();
        dispatch({ type: "SET_RECENT", workspaces });

        dispatch({ type: "SET_LOADING", loading: true, message: "Loading project state..." });
        await loadAllDataInternal();
        dispatch({ type: "SET_LOADING", loading: true, message: "Restoring sessions..." });
        await refreshSessions();

        dispatch({ type: "SET_LOADING", loading: true, message: "Starting file watcher..." });
        try {
          await commands.startWatcher();
          dispatch({ type: "SET_WATCHER", active: true });
        } catch {
          // Watcher is optional
        }

        dispatch({ type: "SET_VIEW", view: "pulse" });
        dispatch({ type: "SET_SCREEN", screen: "app" });
      } catch (err) {
        dispatch({ type: "SET_ERROR", error: typeof err === "string" ? err : "Failed to open workspace" });
      } finally {
        dispatch({ type: "SET_LOADING", loading: false });
      }
    },
    [beginReadStateForWorkspace, loadAllDataInternal, refreshSessions],
  );

  const initializeWorkspaceKit = useCallback(
    async (path: string) => {
      dispatch({ type: "SET_LOADING", loading: true, message: "Initializing LMBrain Lite kit...", path });
      dispatch({ type: "SET_ERROR", error: null });
      try {
        await commands.initializeWorkspaceKit(path);
        await openWorkspace(path);
      } catch (err) {
        dispatch({
          type: "SET_ERROR",
          error: typeof err === "string" ? err : "Failed to initialize LMBrain Lite kit",
        });
      } finally {
        dispatch({ type: "SET_LOADING", loading: false });
      }
    },
    [openWorkspace],
  );

  const clearWorkspaceSelection = useCallback(() => {
    dispatch({ type: "SET_WORKSPACE", info: null });
    dispatch({ type: "SET_ERROR", error: null });
  }, []);

  const navigateTo = useCallback(
    (view: AppView) => {
      dispatch({ type: "SET_VIEW", view });
      dispatch({ type: "SET_CMDK", open: false });
      viewRef.current = view;
      markPageRead(view);
    },
    [markPageRead],
  );

  const toggleCmdk = useCallback(() => {
    dispatch({ type: "SET_CMDK", open: !state.cmdkOpen });
  }, [state.cmdkOpen]);

  const closeCmdk = useCallback(() => {
    dispatch({ type: "SET_CMDK", open: false });
  }, []);

  const showToast = useCallback((message: string) => {
    if (toastTimer.current) clearTimeout(toastTimer.current);
    dispatch({ type: "SET_TOAST", toast: message });
    toastTimer.current = setTimeout(() => dispatch({ type: "SET_TOAST", toast: null }), 2600);
  }, []);

  const takeoverStandardProject = useCallback(
    async (path: string) => {
      dispatch({ type: "SET_LOADING", loading: true, message: "Taking over the standard project...", path });
      dispatch({ type: "SET_ERROR", error: null });
      try {
        const result = await commands.takeoverStandardProject(path);
        const carried = result.carried.filter((family) => family.count > 0).map((family) => `${family.family} ${family.count}`).join(", ");
        await openWorkspace(path);
        showToast(`Taken over as a Lite project. Carried: ${carried || "nothing to carry"}. .lmbrain/ was not touched.`);
      } catch (err) {
        dispatch({
          type: "SET_ERROR",
          error: typeof err === "string" ? err : "Failed to take over the standard project",
        });
      } finally {
        dispatch({ type: "SET_LOADING", loading: false });
      }
    },
    [openWorkspace, showToast],
  );

  const approveMilestone = useCallback(
    async (milestoneId: string) => {
      const milestone = await commands.approveMilestone(milestoneId);
      showToast(`${milestone.id} approved. The agent can start it now.`);
      await loadAllDataInternal();
    },
    [loadAllDataInternal, showToast],
  );

  const reorderMilestones = useCallback(
    async (milestoneIds: string[]) => {
      await commands.reorderMilestones(milestoneIds);
      showToast("Priorities saved to the milestone files.");
      await loadAllDataInternal();
    },
    [loadAllDataInternal, showToast],
  );

  const createSession = useCallback(
    async (request: { host: AgentHost; route: ModelRoute; model?: string; claude_model?: ClaudeModel; label?: string; worktree?: string }) => {
      const id = await commands.sessionStart(request);
      const info = (await commands.sessionList()).find((session) => session.id === id);
      const session: SessionInfo = info ?? {
        id,
        label:
          request.label?.trim() ||
          (request.route === "ollama" && request.model ? `Claude via ${request.model}` : "Claude"),
        host: request.host,
        route: request.route,
        model: request.route === "ollama" ? (request.model ?? null) : (request.claude_model ?? null),
        status: "running",
        exit_code: null,
        subagent_request: null,
        host_session_id: null,
        worktree: request.worktree ?? null,
      };
      dispatch({ type: "ADD_SESSION", session });
      dispatch({ type: "SET_VIEW", view: "sessions" });
      return id;
    },
    [],
  );

  const closeSession = useCallback(async (id: string) => {
    try {
      await commands.sessionKill(id);
    } catch (error) {
      console.error("Failed to close session:", error);
    } finally {
      dispatch({ type: "REMOVE_SESSION", id });
    }
  }, []);

  const goToPicker = useCallback(async () => {
    commands.stopWatcher().catch(() => {});
    // The app-hosted browser dies with the workspace (#16).
    commands.browserStop().catch(() => {});
    dispatch({ type: "SET_WATCHER", active: false });
    await Promise.all(state.sessions.map((session) => commands.sessionKill(session.id).catch(() => {})));
    dispatch({ type: "CLEAR_SESSIONS" });
    dispatch({ type: "SET_WORKSPACE", info: null });
    dispatch({ type: "SET_SCREEN", screen: "picker" });
    dispatch({ type: "SET_EXIT_CONFIRM", show: false });
    readPathRef.current = null;
    seedPendingRef.current = false;
    applyReadState({}, false);
    try {
      const workspaces = await commands.listRecentWorkspaces();
      dispatch({ type: "SET_RECENT", workspaces });
    } catch {
      // The picker falls back to the last known list.
    }
  }, [applyReadState, state.sessions]);

  const triggerLeaveWorkspace = useCallback(() => {
    dispatch({ type: "SET_EXIT_CONFIRM", show: true });
  }, []);

  const cancelLeaveWorkspace = useCallback(() => {
    dispatch({ type: "SET_EXIT_CONFIRM", show: false });
  }, []);

  const openDetailArtifact = useCallback((artifact: DetailArtifact | null) => {
    dispatch({ type: "SET_DETAIL_ARTIFACT", artifact });
  }, []);

  const setActiveSession = useCallback((id: string | null) => {
    dispatch({ type: "SET_ACTIVE_SESSION", id });
  }, []);

  const setSessions = useCallback((sessions: SessionInfo[]) => {
    dispatch({ type: "SET_SESSIONS", sessions });
  }, []);

  const setShowWindowCloseConfirm = useCallback((show: boolean) => {
    dispatch({ type: "SET_WINDOW_CLOSE_CONFIRM", show });
  }, []);

  const setWorkspaceNotice = useCallback((notice: string | null) => {
    dispatch({ type: "SET_WORKSPACE_NOTICE", notice });
  }, []);

  const setWikiPage = useCallback((page: WikiPage | null) => {
    dispatch({ type: "SET_WIKI_PAGE", page });
  }, []);

  const setWikiTree = useCallback((tree: WikiTree) => {
    dispatch({ type: "SET_WIKI_TREE", tree });
  }, []);

  return (
    <WorkspaceContext.Provider
      value={{
        state,
        unreadCounts,
        openWorkspace,
        initializeWorkspaceKit,
        takeoverStandardProject,
        loadAllData,
        refreshWorkspaceData,
        refreshRecentWorkspaces,
        clearWorkspaceSelection,
        navigateTo,
        toggleCmdk,
        closeCmdk,
        goToPicker,
        openDetailArtifact,
        triggerLeaveWorkspace,
        cancelLeaveWorkspace,
        approveMilestone,
        reorderMilestones,
        createSession,
        closeSession,
        refreshSessions,
        refreshSubagents,
        setActiveSession,
        setSessions,
        setShowWindowCloseConfirm,
        setWorkspaceNotice,
        setWikiPage,
        setWikiTree,
        showToast,
      }}
    >
      {children}
    </WorkspaceContext.Provider>
  );
}
