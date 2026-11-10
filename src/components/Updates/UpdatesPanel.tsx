import { useEffect, type ComponentType } from "react";
import { Icon } from "../Shared/Icon";
import { MarkdownRenderer } from "../../lib/markdown";
import { blockerMessage, check, install, progressPercent, setCheckOnLaunch, useUpdates } from "../../lib/updates";
import "./updates.css";

function formatTimestamp(value: string | null): string {
  if (!value) return "Never";
  const parsed = new Date(value);
  return Number.isNaN(parsed.getTime()) ? value : parsed.toLocaleString();
}

type SwitchComponent = ComponentType<{ checked: boolean; disabled?: boolean; onChange: (next: boolean) => void; label: string }>;

/** Settings → Updates (#51): the installed and the available version as a line, the release notes, and the download progress. */
export function UpdatesPanel({ Switch }: { Switch: SwitchComponent }) {
  const { status, checking, installing, progress, error } = useUpdates();

  useEffect(() => {
    if (!status && !checking) void check();
  }, [status, checking]);

  const percent = progressPercent(progress);
  const available = status?.available_version ?? null;
  const state = available ? "available" : status?.blocked_by ? "blocked" : status ? "current" : "unknown";

  return (
    <div className="lt-updates">
      <section className={`lt-updates-line lt-updates-line--${state}`} aria-label={available ? `Version ${status?.current_version ?? "unknown"} installed, ${available} available` : `Version ${status?.current_version ?? "unknown"} installed`}>
        <div className="lt-updates-node">
          <span className="lt-updates-node-label">Installed</span>
          <span className="lt-updates-node-version">{status?.current_version ?? "Unknown"}</span>
        </div>
        <div className="lt-updates-path" aria-hidden="true">
          <span className="lt-updates-path-line" />
          {installing && <span className="lt-updates-path-fill" style={{ width: percent === null ? undefined : `${percent}%` }} data-indeterminate={percent === null ? "" : undefined} />}
        </div>
        <div className={`lt-updates-node${available ? " is-target" : ""}`}>
          <span className="lt-updates-node-label">Available</span>
          <span className="lt-updates-node-version">{available ?? (status?.blocked_by ? "Unknown" : status ? "Up to date" : "…")}</span>
        </div>
      </section>

      <div className="lt-updates-actions">
        <button type="button" className="lt-btn lt-btn--ghost" disabled={checking || installing} onClick={() => void check()}>
          <Icon name="refresh" size={13} className={checking ? "lmbrain-loading-spinner" : undefined} />
          {checking ? "Checking…" : "Check now"}
        </button>
        {available && (
          <button type="button" className="lt-btn lt-btn--primary" disabled={installing} aria-busy={installing} onClick={() => void install()}>
            <Icon name="download" size={13} />
            {installing ? (percent === null ? "Installing…" : `Installing ${percent}%`) : `Install ${available}`}
          </button>
        )}
        <span className="lt-dim lt-updates-checked">Last checked {formatTimestamp(status?.checked_at ?? null)}</span>
      </div>

      {installing && (
        <div className="lt-updates-progress" role="status">
          <span className="lt-updates-bar" aria-hidden="true">
            <span style={{ width: percent === null ? undefined : `${percent}%` }} data-indeterminate={percent === null ? "" : undefined} />
          </span>
          {percent === null ? "Downloading the update…" : `Downloaded ${percent}% of the update.`}
        </div>
      )}
      {status?.blocked_by && (
        <div className="lt-updates-blocked" role="status">
          <Icon name="warning" size={14} /> {blockerMessage(status.blocked_by)}
        </div>
      )}
      {error && (
        <div className="lt-updates-error" role="alert">
          {error}
        </div>
      )}

      {available && status?.notes && (
        <section className="lt-updates-release" aria-label={`What is in ${available}`}>
          <h3>What is in {available}</h3>
          <MarkdownRenderer content={status.notes} className="lt-updates-notes" />
        </section>
      )}

      <div className="lt-updates-auto">
        <div>
          <div className="lt-updates-auto-title">Check for updates when the app starts</div>
          <div className="lt-dim lt-updates-note">This preference is local to this machine, like the other settings here. Nothing goes into the kit.</div>
        </div>
        <Switch checked={status?.check_on_launch ?? false} disabled={!status} onChange={(next) => void setCheckOnLaunch(next)} label="Check for updates when the app starts" />
      </div>
    </div>
  );
}
