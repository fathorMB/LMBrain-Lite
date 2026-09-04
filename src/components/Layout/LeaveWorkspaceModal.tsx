import { useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { useDialog } from "../../hooks/useDialog";
import * as commands from "../../lib/commands";

export function LeaveWorkspaceModal() {
  const { state, goToPicker, cancelLeaveWorkspace } = useWorkspace();
  const [status, setStatus] = useState<"idle" | "leaving" | "failed">("idle");
  const [failures, setFailures] = useState<string[]>([]);

  const { dialogRef, handleKeyDown } = useDialog<HTMLDivElement>({
    isOpen: state.showExitConfirm,
    onClose: cancelLeaveWorkspace,
  });

  const running = state.sessions.filter((s) => s.status === "running");

  const handleLeave = async () => {
    setStatus("leaving");
    setFailures([]);
    const errors: string[] = [];
    try {
      await commands.stopWatcher();
    } catch (err) {
      errors.push(`File watcher: ${err}`);
    }
    for (const session of state.sessions) {
      try {
        await commands.sessionKill(session.id);
      } catch (err) {
        errors.push(`Session "${session.label}": ${err}`);
      }
    }
    if (errors.length > 0) {
      setFailures(errors);
      setStatus("failed");
    } else {
      await goToPicker();
    }
  };

  if (!state.showExitConfirm) return null;

  return (
    <div
      role="presentation"
      className="lt-modal"
      onKeyDown={handleKeyDown}
      onClick={(e) => {
        if (e.target === e.currentTarget) cancelLeaveWorkspace();
      }}
    >
      <div ref={dialogRef} role="dialog" aria-modal="true" aria-labelledby="leave-workspace-title" className="lt-modal-box">
        <h2 id="leave-workspace-title">Leave this workspace?</h2>
        <p>
          You return to the workspace picker. Running agent sessions for <b>{state.currentWorkspace?.name ?? "this workspace"}</b> are stopped first.
        </p>
        {state.sessions.length > 0 && (
          <div className="lt-list">
            {state.sessions.map((session) => (
              <div className="lt-item" key={session.id}>
                <span className="lt-chip">
                  <span className={`lt-dot${session.status === "running" ? "" : " lt-dot--idle"}`} />
                </span>
                <div className="lt-item-grow">
                  <div className="lt-item-t">{session.label}</div>
                  <div className="lt-item-s">{session.status === "running" ? "running · will be stopped" : "already exited"}</div>
                </div>
              </div>
            ))}
          </div>
        )}
        {status === "leaving" && (
          <div className="lt-warnbox" style={{ marginTop: 12 }}>
            Stopping the watcher and {running.length} agent process{running.length === 1 ? "" : "es"}…
          </div>
        )}
        {status === "failed" && (
          <div className="lt-critbox" role="alert" style={{ marginTop: 12 }}>
            <div style={{ fontWeight: 700, marginBottom: 6 }}>Some processes failed to stop:</div>
            <ul style={{ margin: 0, paddingLeft: 18, lineHeight: 1.45 }}>
              {failures.map((f, i) => (
                <li key={i}>{f}</li>
              ))}
            </ul>
          </div>
        )}
        <div className="lt-modal-foot">
          {status === "failed" ? (
            <>
              <button type="button" className="lt-btn lt-btn--ghost" onClick={cancelLeaveWorkspace}>
                Cancel
              </button>
              <button type="button" className="lt-btn" onClick={() => void handleLeave()}>
                Retry
              </button>
              <button type="button" className="lt-btn lt-btn--danger" onClick={() => void goToPicker()}>
                Force return
              </button>
            </>
          ) : (
            <>
              <button type="button" data-safe-action className="lt-btn lt-btn--ghost" disabled={status === "leaving"} onClick={cancelLeaveWorkspace}>
                Cancel
              </button>
              <button type="button" className="lt-btn lt-btn--danger" disabled={status === "leaving"} onClick={() => void handleLeave()}>
                {running.length ? "Stop sessions and leave" : "Leave workspace"}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
