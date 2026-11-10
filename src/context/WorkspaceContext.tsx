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
  AppView,
  DetailArtifact,
  Dream,
  ProjectMemory,
  FileEvent,
  GitInfo,
  KitDiagnostic,
  KitFeedbackNote,
  ProjectStatistics,
  PulseData,
  Roadmap,
  Skill,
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
  cmdkOpen: boolean;
  watcherActive: boolean;
  dataRefreshing: boolean;
  loading: boolean;
  loadingMessage: string;
  loadingPath: string | null;
  workspaceNotice: string | null;
  error: string | null;
  detailArtifact: DetailArtifact | null;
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
  | { type: "SET_TOAST"; toast: string | null };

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
  cmdkOpen: false,
  watcherActive: false,
  dataRefreshing: false,
  loading: false,
  loadingMessage: "Preparing workspace...",
  loadingPath: null,
  workspaceNotice: null,
  error: null,
  detailArtifact: null,
  toast: null,
};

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
    case "SET_TOAST":
      return { ...state, toast: action.toast };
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
  approveMilestone: (milestoneId: string) => Promise<void>;
  reorderMilestones: (milestoneIds: string[]) => Promise<void>;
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

  const fetchWorkspaceData = useMemo(
    () =>
      createTrailingRefreshCoordinator<Partial<WorkspaceState>>(async () => {
        const [snapshot, kitFeedbackNotes] = await Promise.all([
          commands.getWorkspaceSnapshot(),
          fetchKitFeedbackNotes(),
        ]);
        return {
          kitFeedbackNotes,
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
    [beginReadStateForWorkspace, loadAllDataInternal],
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

  const goToPicker = useCallback(async () => {
    // Nothing in the workspace needs a confirmation: the app hosts no agent.
    commands.stopWatcher().catch(() => {});
    dispatch({ type: "SET_WATCHER", active: false });
    dispatch({ type: "SET_WORKSPACE", info: null });
    dispatch({ type: "SET_SCREEN", screen: "picker" });
    readPathRef.current = null;
    seedPendingRef.current = false;
    applyReadState({}, false);
    try {
      const workspaces = await commands.listRecentWorkspaces();
      dispatch({ type: "SET_RECENT", workspaces });
    } catch {
      // The picker falls back to the last known list.
    }
  }, [applyReadState]);

  const openDetailArtifact = useCallback((artifact: DetailArtifact | null) => {
    dispatch({ type: "SET_DETAIL_ARTIFACT", artifact });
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
        approveMilestone,
        reorderMilestones,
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
