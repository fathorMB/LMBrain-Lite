import { useWorkspace } from "../../hooks/useWorkspace";
import { isUnreadPage, navItemAccessibleName } from "../../lib/unreadState";
import { Icon } from "../Shared/Icon";
import { NAV_ITEMS, type NavItem } from "./navItems";
import "./shell.css";

function Brand() {
  return (
    <div className="lt-brand">
      <svg viewBox="0 0 32 32" fill="none" stroke="#22D3EE" strokeWidth="1.6" strokeLinejoin="round" aria-hidden="true">
        <path d="M16 3 L28 9.5 V22.5 L16 29 L4 22.5 V9.5 Z" />
        <path d="M16 3 V29 M4 9.5 L28 22.5 M28 9.5 L4 22.5" opacity=".45" />
        <circle cx="16" cy="16" r="3.2" fill="#22D3EE" stroke="none" />
      </svg>
      <div>
        <h1>
          LMBrain <span>Lite</span>
        </h1>
      </div>
    </div>
  );
}

export function Sidebar() {
  const { state, unreadCounts, navigateTo, triggerLeaveWorkspace } = useWorkspace();
  const runningSessions = state.sessions.filter((s) => s.status === "running").length;
  const ws = state.currentWorkspace;

  const renderItem = (item: NavItem) => {
    const active = state.view === item.key || (item.key === "settings" && state.view === "harnesses");
    const unread = isUnreadPage(item.key) ? (unreadCounts[item.key] ?? 0) : 0;
    const badge = item.key === "sessions" ? runningSessions : unread;
    return (
      <button
        key={item.key}
        type="button"
        className={`lt-nav-item${active ? " lt-nav-item--active" : ""}`}
        aria-current={active ? "page" : undefined}
        aria-label={navItemAccessibleName(item.label, unread)}
        onClick={() => navigateTo(item.key)}
      >
        <Icon name={item.icon} size={17} />
        <span>{item.label}</span>
        {badge > 0 && (
          <span className={`lt-nav-badge${item.key === "sessions" ? " lt-nav-badge--live" : ""}`} aria-hidden="true">
            {badge}
          </span>
        )}
      </button>
    );
  };

  return (
    <aside className="lt-side">
      <Brand />
      <div className="lt-nav-label">Workspace</div>
      <nav className="lt-nav" aria-label="Workspace">
        {NAV_ITEMS.map(renderItem)}
      </nav>
      <nav className="lt-nav lt-nav--bottom" aria-label="Application">
        {renderItem({ key: "settings", icon: "settings", label: "Settings" })}
        <button type="button" className="lt-nav-item lt-nav-item--leave" onClick={triggerLeaveWorkspace}>
          <Icon name="leave" size={17} />
          <span>Leave workspace</span>
        </button>
      </nav>
      <div className="lt-ws">
        <div style={{ minWidth: 0, flex: 1 }}>
          <div className="lt-ws-name">{ws?.name ?? "No workspace"}</div>
          <div className="lt-ws-path" title={ws?.path}>
            {ws?.path ?? ""}
          </div>
        </div>
        <button
          type="button"
          className="lt-btn lt-btn--ghost lt-btn--icon"
          title="Switch workspace"
          aria-label="Switch workspace"
          onClick={triggerLeaveWorkspace}
        >
          <Icon name="switch" size={14} />
        </button>
      </div>
    </aside>
  );
}
