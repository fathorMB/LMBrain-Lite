import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { useWorkspace } from "../../hooks/useWorkspace";
import { listRecentWorkspaces, removeRecentWorkspace } from "../../lib/commands";
import type { WorkspaceSummary } from "../../types";
import { Icon } from "../Shared/Icon";
import { useMotion } from "../Viz";
import { FirstRun, LivePreview } from "./LivePreview";
import { WorkspaceCardView } from "./WorkspaceCardView";
import { WorkspacePreview } from "./WorkspacePreview";
import { nextCardIndex } from "./model";
import { useWorkspaceCards } from "./useWorkspaceCards";
import "./picker.css";

/** How far the glow follows the pointer: 0 stays in the centre, 1 is under the pointer. */
const GLOW_FOLLOW = 0.35;

/** The number of cards in the first row of the grid. */
function gridColumns(grid: HTMLElement | null): number {
  const items = grid ? Array.from(grid.children) as HTMLElement[] : [];
  const top = items[0]?.offsetTop;
  if (top === undefined) return 1;
  return Math.max(1, items.filter((item) => item.offsetTop === top).length);
}

export function RepositoryPicker() {
  const { state, openWorkspace, showToast } = useWorkspace();
  const [recentItems, setRecentItems] = useState<WorkspaceSummary[]>(state.recentWorkspaces);
  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [selected, setSelected] = useState(0);
  const [confirmPath, setConfirmPath] = useState<string | null>(null);
  const gridRef = useRef<HTMLDivElement | null>(null);
  const cardRefs = useRef<Array<HTMLDivElement | null>>([]);
  const glowRef = useRef<HTMLDivElement | null>(null);
  const motion = useMotion();
  const { cards, pending } = useWorkspaceCards(recentItems.map((item) => item.path));

  useEffect(() => {
    listRecentWorkspaces().then(setRecentItems).catch(() => {});
    getVersion()
      .then(setAppVersion)
      .catch(() => setAppVersion(null));
  }, []);

  const handleOpenWorkspace = async () => {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const chosen = await open({ directory: true, multiple: false, title: "Choose a repository folder" });
      if (chosen) {
        await openWorkspace(chosen as string);
      }
    } catch (err) {
      console.error("Failed to open folder picker:", err);
    }
  };

  const handleRemoveRecent = async (path: string, index: number) => {
    setConfirmPath(null);
    try {
      await removeRecentWorkspace(path);
      const next = await listRecentWorkspaces();
      setRecentItems(next);
      const focus = Math.min(index, next.length - 1);
      setSelected(Math.max(focus, 0));
      requestAnimationFrame(() => cardRefs.current[focus]?.focus());
      showToast("Removed from recent.");
    } catch (err) {
      console.error("Failed to remove recent workspace:", err);
    }
  };

  const moveTo = useCallback((index: number) => {
    setSelected(index);
    cardRefs.current[index]?.focus();
  }, []);

  const onCardKeyDown = (event: KeyboardEvent<HTMLDivElement>, item: WorkspaceSummary, index: number) => {
    // Escape from the confirmation buttons arrives here too.
    if (confirmPath === item.path) {
      if (event.key === "Escape") {
        event.preventDefault();
        setConfirmPath(null);
        cardRefs.current[index]?.focus();
      }
      return;
    }
    if (event.target !== event.currentTarget) return;
    if (event.key === "Enter") {
      event.preventDefault();
      void openWorkspace(item.path);
      return;
    }
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      setConfirmPath(item.path);
      return;
    }
    const next = nextCardIndex(event.key, index, recentItems.length, gridColumns(gridRef.current));
    if (next !== null) {
      event.preventDefault();
      moveTo(next);
    }
  };

  const onPointerMove = (event: PointerEvent<HTMLDivElement>) => {
    const glow = glowRef.current;
    if (!glow || !motion.enabled) return;
    const box = event.currentTarget.getBoundingClientRect();
    const x = (event.clientX - box.left - box.width / 2) * GLOW_FOLLOW;
    const y = (event.clientY - box.top - box.height / 2) * GLOW_FOLLOW;
    glow.style.transform = `translate3d(${x.toFixed(1)}px, ${y.toFixed(1)}px, 0)`;
  };

  const ws = state.currentWorkspace;
  // Initialize, take over and errors keep their pane: they need a decision.
  const needsDecision = (Boolean(state.error) && !ws) || ws?.health === "none";
  const firstRun = recentItems.length === 0 && !needsDecision;
  const current = recentItems[Math.min(selected, recentItems.length - 1)];
  const versionLine = appVersion ? `v${appVersion}` : "LMBrain Lite";

  return (
    <div className="lt-picker" onPointerMove={onPointerMove}>
      {motion.enabled && <div ref={glowRef} className="lt-picker-glow" aria-hidden="true" />}
      <div className={`lt-picker-box${firstRun ? " lt-picker-box--first" : ""}`}>
        <div className="lt-picker-left">
          <div className="lt-picker-top">
            <div className="lt-brand">
              <Icon name="logo" size={32} className="lt-brand-icon" />
              <div>
                <h1>
                  LMBrain <span>Lite</span>
                </h1>
                <small>{firstRun ? "Welcome" : "Open a repository"}</small>
              </div>
            </div>
            {!firstRun && (
              <button type="button" className="lt-btn lt-btn--primary" onClick={() => void handleOpenWorkspace()}>
                <Icon name="folder" size={15} />
                Choose repository folder…
              </button>
            )}
          </div>

          {firstRun ? (
            <FirstRun onChoose={() => void handleOpenWorkspace()} />
          ) : (
            <>
              <div className="lt-eyebrow lt-picker-hint">
                <span>Recent workspaces · {recentItems.length}</span>
                <span className="lt-dim" aria-hidden="true">
                  <kbd>←↑↓→</kbd> move · <kbd>Enter</kbd> open · <kbd>Del</kbd> remove
                </span>
              </div>
              <div ref={gridRef} className="lt-wsgrid lt-stagger" role="listbox" aria-label="Recent workspaces" aria-orientation="horizontal">
                {recentItems.map((item, index) => (
                  <WorkspaceCardView
                    key={item.path}
                    ref={(element) => {
                      cardRefs.current[index] = element;
                    }}
                    summary={item}
                    card={cards.get(item.path)}
                    loading={pending.has(item.path)}
                    index={index}
                    selected={index === selected}
                    tabStop={index === selected}
                    confirmingRemove={confirmPath === item.path}
                    onSelect={() => setSelected(index)}
                    onOpen={() => void openWorkspace(item.path)}
                    onAskRemove={() => {
                      setSelected(index);
                      setConfirmPath(item.path);
                    }}
                    onConfirmRemove={() => void handleRemoveRecent(item.path, index)}
                    onCancelRemove={() => {
                      setConfirmPath(null);
                      cardRefs.current[index]?.focus();
                    }}
                    onKeyDown={(event) => onCardKeyDown(event, item, index)}
                  />
                ))}
              </div>
              <div className="lt-dim lt-picker-note">Older workspaces stay remembered. Remove one and the next one shows up.</div>
            </>
          )}
          {firstRun && <div className="lt-dim lt-picker-version">{versionLine}</div>}
        </div>

        {!firstRun && (
          <div className="lt-picker-right">
            {!needsDecision && current ? (
              <LivePreview summary={current} card={cards.get(current.path)} loading={pending.has(current.path)} onOpen={() => void openWorkspace(current.path)} />
            ) : (
              <WorkspacePreview appVersion={appVersion} />
            )}
          </div>
        )}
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
