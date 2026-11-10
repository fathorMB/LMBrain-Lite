import { useEffect, useRef } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { WorkspaceProvider } from "./context/WorkspaceContext";
import { useWorkspace } from "./hooks/useWorkspace";
import { AppShell } from "./components/Layout/AppShell";
import { TooltipLayer } from "./components/Viz/Tooltip";
import { closeWindow } from "./lib/windowClose";
import * as commands from "./lib/commands";

function AppInner() {
  const { toggleCmdk, closeCmdk } = useWorkspace();
  const closeRequestInFlight = useRef(false);

  // Global keyboard shortcuts
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const k = e.key.toLowerCase();
      if ((e.metaKey || e.ctrlKey) && k === "k") {
        e.preventDefault();
        toggleCmdk();
      } else if (e.key === "Escape") {
        closeCmdk();
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [toggleCmdk, closeCmdk]);

  // Tauri prevents native close while a JS close listener exists. Handle every
  // request explicitly: stop the file watcher, then destroy the window.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    async function setupCloseHandler() {
      try {
        const appWindow = getCurrentWindow();
        const removeListener = await appWindow.onCloseRequested(async (event) => {
          // @tauri-apps/api destroys the window after this handler resolves
          // unless preventDefault is set. Claim the request synchronously, so
          // the watcher stops before the window goes.
          event.preventDefault();
          if (closeRequestInFlight.current) return;
          closeRequestInFlight.current = true;
          try {
            await closeWindow({
              stopWatcher: commands.stopWatcher,
              destroy: () => appWindow.destroy(),
            });
          } finally {
            closeRequestInFlight.current = false;
          }
        });
        if (disposed) {
          removeListener();
        } else {
          unlisten = removeListener;
        }
      } catch {
        // Fallback for non-Tauri browser environments
      }
    }
    void setupCloseHandler();
    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, []);

  return (
    <>
      <AppShell />
      <TooltipLayer />
    </>
  );
}

export default function App() {
  return (
    <WorkspaceProvider>
      <AppInner />
    </WorkspaceProvider>
  );
}
