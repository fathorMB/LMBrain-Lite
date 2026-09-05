import type { SessionInfo } from "../../types";
import { Icon } from "../Shared/Icon";

export interface SessionTabProps {
  session: SessionInfo;
  active: boolean;
  onSelect: () => void;
  onClose: () => void;
}

const HOST_SHORT: Record<string, string> = { claude: "CC" };

/** One row in the session list. Not a real <button>: it holds a close button. */
export function SessionTab({ session, active, onSelect, onClose }: SessionTabProps) {
  const running = session.status === "running";
  const where = session.worktree ? ` · wt:${session.worktree}` : "";
  const meta = running
    ? `running · ${session.host}${session.model ? ` · ${session.model}` : ""}${where}`
    : `${session.exit_code === null ? "exited" : `exit ${session.exit_code}`}${where}`;
  return (
    <div
      role="tab"
      tabIndex={0}
      aria-selected={active}
      className={`lt-sess${active ? " lt-sess--sel" : ""}`}
      onClick={onSelect}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSelect();
        }
      }}
    >
      <span className={`lt-sess-host lt-sess-host--${session.host}${session.subagent_request ? " lt-sess-host--sub" : ""}`} title={session.subagent_request ? `Sub-agent · ${session.subagent_request}` : undefined}>
        {session.subagent_request ? "SA" : (HOST_SHORT[session.host] ?? session.host)}
      </span>
      <div style={{ minWidth: 0, flex: 1 }}>
        <div className="lt-sess-label">{session.label || session.host}</div>
        <div className="lt-sess-meta">{meta}</div>
      </div>
      <span className={`lt-dot${running ? "" : session.exit_code === 0 || session.exit_code === null ? " lt-dot--idle" : " lt-dot--crit"}`} />
      <button
        type="button"
        className="lt-sess-close"
        aria-label={`Close session ${session.label || session.host}`}
        onClick={(e) => {
          e.stopPropagation();
          onClose();
        }}
      >
        <Icon name="close" size={12} />
      </button>
    </div>
  );
}
