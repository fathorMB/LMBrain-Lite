import "./WindowCloseConfirmModal.css";
import { Icon } from "../Shared/Icon";
import { useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useWorkspace } from "../../hooks/useWorkspace";
import { useDialog } from "../../hooks/useDialog";
import * as commands from "../../lib/commands";

export function WindowCloseConfirmModal() {
  const { state, setShowWindowCloseConfirm } = useWorkspace();
  const [status, setStatus] = useState<"idle" | "closing" | "failed">("idle");
  const [failures, setFailures] = useState<string[]>([]);
  const [openSessions] = useState(() => state.sessions);
  const activeSessions = openSessions.filter((session) => session.status === "running");

  const dismiss = () => {
    if (status === "closing") return;
    setShowWindowCloseConfirm(false);
  };

  const { dialogRef, handleKeyDown } = useDialog<HTMLDivElement>({
    isOpen: true,
    onClose: dismiss,
  });

  const closeWindow = async (force = false) => {
    setStatus("closing");
    setFailures([]);
    const errors: string[] = [];

    if (!force) {
      try {
        await commands.stopWatcher();
        await commands.browserStop().catch(() => {});
      } catch (error) {
        errors.push(`File watcher: ${String(error)}`);
      }
      const results = await Promise.allSettled(
        activeSessions.map((session) => commands.sessionKill(session.id)),
      );
      results.forEach((result, index) => {
        if (result.status === "rejected") {
          const session = activeSessions[index];
          errors.push(`${session?.label ?? "Session"}: ${String(result.reason)}`);
        }
      });
    }

    if (errors.length > 0) {
      setFailures(errors);
      setStatus("failed");
      return;
    }

    try {
      await getCurrentWindow().destroy();
    } catch (error) {
      setFailures([`Window: ${String(error)}`]);
      setStatus("failed");
    }
  };

  return (
    <div
      role="presentation"
      onKeyDown={handleKeyDown}
      onClick={(event) => {
        if (event.target === event.currentTarget) dismiss();
      }}
      className="lt-window-close-confirm-modal-1"
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="window-close-title"
        aria-describedby="window-close-description"
        className="lt-window-close-confirm-modal-2"
      >
        <div className="lt-window-close-confirm-modal-3">
          <div
            aria-hidden="true"
            className="lt-window-close-confirm-modal-4"
          >
            <Icon name="warning" size={21} />
          </div>
          <div>
            <h2 id="window-close-title" className="lt-window-close-confirm-modal-5">
              Close LMBrain Lite?
            </h2>
            <div className="lt-window-close-confirm-modal-6">
              {activeSessions.length > 0
                ? "Active agent work will be stopped"
                : "Open session tabs will be closed"}
            </div>
          </div>
        </div>

        <p
          id="window-close-description"
          className="lt-window-close-confirm-modal-7"
        >
          {openSessions.length === 1
            ? `The session “${openSessions[0]?.label ?? "Session"}” is still open.`
            : `${openSessions.length} agent sessions are still open.`}{" "}
          {activeSessions.length > 0
            ? `Closing the application will stop ${activeSessions.length === 1 ? "the running process" : `${activeSessions.length} running processes`}.`
            : "Closing the application will discard the open session tabs."}
        </p>

        {status === "closing" && (
          <div role="status" className="lt-window-close-confirm-modal-8">
            Stopping active sessions…
          </div>
        )}

        {status === "failed" && (
          <div
            role="alert"
            className="lt-window-close-confirm-modal-9"
          >
            Some processes could not be stopped: {failures.join("; ")}
          </div>
        )}

        <div className="lt-window-close-confirm-modal-10">
          <button
            type="button"
            data-safe-action
            disabled={status === "closing"}
            onClick={dismiss}
            className={["lt-window-close-confirm-modal-13", (status === "closing" ? "lt-window-close-confirm-modal-11" : "lt-window-close-confirm-modal-12")].filter(Boolean).join(" ")}
          >
            Keep app open
          </button>
          <button
            type="button"
            disabled={status === "closing"}
            onClick={() => void closeWindow(status === "failed")}
            className={["lt-window-close-confirm-modal-18", (status === "failed" ? "lt-window-close-confirm-modal-14" : "lt-window-close-confirm-modal-15"), (status === "closing" ? "lt-window-close-confirm-modal-11" : "lt-window-close-confirm-modal-12"), (status === "closing" ? "lt-window-close-confirm-modal-16" : "lt-window-close-confirm-modal-17")].filter(Boolean).join(" ")}
          >
            {status === "failed" ? "Close anyway" : "Close LMBrain Lite"}
          </button>
        </div>
      </div>
    </div>
  );
}
