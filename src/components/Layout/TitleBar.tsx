import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useWorkspace } from "../../hooks/useWorkspace";
import "./titlebar.css";

/**
 * Custom window chrome: the native decorations are off in tauri.conf.json.
 * The bar is a drag region; the three controls call the window API. Close goes
 * through `onCloseRequested`, so the running-session confirmation still applies.
 */
export function TitleBar() {
  const { state } = useWorkspace();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    (async () => {
      try {
        const win = getCurrentWindow();
        setMaximized(await win.isMaximized());
        const stop = await win.onResized(async () => {
          try {
            setMaximized(await win.isMaximized());
          } catch {
            // Not running under Tauri.
          }
        });
        if (disposed) stop();
        else unlisten = stop;
      } catch {
        // Not running under Tauri (browser preview).
      }
    })();
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const call = (action: "minimize" | "toggleMaximize" | "close") => async () => {
    try {
      const win = getCurrentWindow();
      if (action === "minimize") await win.minimize();
      else if (action === "toggleMaximize") await win.toggleMaximize();
      else await win.close();
    } catch {
      // Not running under Tauri.
    }
  };

  const ws = state.screen === "app" ? state.currentWorkspace : null;

  return (
    <header className="lt-titlebar" data-tauri-drag-region>
      <div className="lt-titlebar-brand" data-tauri-drag-region>
        <svg viewBox="0 0 32 32" fill="none" stroke="#22D3EE" strokeWidth="1.8" strokeLinejoin="round" aria-hidden="true" data-tauri-drag-region>
          <path d="M16 3 L28 9.5 V22.5 L16 29 L4 22.5 V9.5 Z" />
          <path d="M16 3 V29 M4 9.5 L28 22.5 M28 9.5 L4 22.5" opacity=".45" />
          <circle cx="16" cy="16" r="3.2" fill="#22D3EE" stroke="none" />
        </svg>
        <span data-tauri-drag-region>
          LMBrain <b>Lite</b>
        </span>
        {ws && (
          <span className="lt-titlebar-ws" data-tauri-drag-region>
            <i /> {ws.name}
          </span>
        )}
      </div>
      <div className="lt-titlebar-controls">
        <button type="button" aria-label="Minimize" title="Minimize" onClick={call("minimize")}>
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1 5h8" />
          </svg>
        </button>
        <button type="button" aria-label={maximized ? "Restore" : "Maximize"} title={maximized ? "Restore" : "Maximize"} onClick={call("toggleMaximize")}>
          {maximized ? (
            <svg viewBox="0 0 10 10" aria-hidden="true">
              <path d="M3 1.5h5.5V7M1.5 3h5.5v5.5H1.5z" />
            </svg>
          ) : (
            <svg viewBox="0 0 10 10" aria-hidden="true">
              <rect x="1.5" y="1.5" width="7" height="7" />
            </svg>
          )}
        </button>
        <button type="button" className="lt-titlebar-close" aria-label="Close" title="Close" onClick={call("close")}>
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1.5 1.5l7 7M8.5 1.5l-7 7" />
          </svg>
        </button>
      </div>
    </header>
  );
}
