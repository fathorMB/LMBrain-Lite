import { Icon } from "../Shared/Icon";
import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useWorkspace } from "../../hooks/useWorkspace";
import { UpdateBadge } from "../Updates/UpdateBadge";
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
        <Icon name="logo" size={32} className="lt-brand-icon" dragRegion />
        <span data-tauri-drag-region>
          LMBrain <b>Lite</b>
        </span>
        {ws && (
          <span className="lt-titlebar-ws" data-tauri-drag-region>
            <i /> {ws.name}
          </span>
        )}
        <UpdateBadge />
      </div>
      <div className="lt-titlebar-controls">
        <button type="button" aria-label="Minimize" title="Minimize" onClick={call("minimize")}>
          <Icon name="remove" size={10} />
        </button>
        <button type="button" aria-label={maximized ? "Restore" : "Maximize"} title={maximized ? "Restore" : "Maximize"} onClick={call("toggleMaximize")}>
          {maximized ? (
            <Icon name="restore" size={10} />
          ) : (
            <Icon name="maximize" size={10} />
          )}
        </button>
        <button type="button" className="lt-titlebar-close" aria-label="Close" title="Close" onClick={call("close")}>
          <Icon name="close" size={10} />
        </button>
      </div>
    </header>
  );
}
