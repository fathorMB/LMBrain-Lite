import { useEffect } from "react";
import { Card, Eyebrow } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { MarkdownRenderer } from "../../lib/markdown";
import { blockerMessage, check, install, progressPercent, setCheckOnLaunch, useUpdates } from "../../lib/updates";
import "./updates.css";

function formatTimestamp(value: string | null): string {
  if (!value) return "Never";
  const parsed = new Date(value);
  return Number.isNaN(parsed.getTime()) ? value : parsed.toLocaleString();
}

export function UpdatesPanel({ Switch }: { Switch: React.ComponentType<{ checked: boolean; disabled?: boolean; onChange: (next: boolean) => void; label: string }> }) {
  const { status, checking, installing, progress, error } = useUpdates();

  useEffect(() => {
    if (!status && !checking) void check();
  }, [status, checking]);

  const percent = progressPercent(progress);
  const available = status?.available_version ?? null;

  return (
    <div className="lt-stack lt-updates">
      <div className="lt-grid lt-g3e">
        <Card>
          <Eyebrow>Installed</Eyebrow>
          <div className="lt-mono">{status?.current_version ?? "Unknown"}</div>
        </Card>
        <Card accent={Boolean(available)}>
          <Eyebrow>Available</Eyebrow>
          <div className="lt-mono">{available ?? (status?.blocked_by ? "Unknown" : "Up to date")}</div>
        </Card>
        <Card>
          <Eyebrow>Last checked</Eyebrow>
          <div className="lt-mono">{formatTimestamp(status?.checked_at ?? null)}</div>
        </Card>
      </div>

      <Card flat>
        <Eyebrow>Check for updates</Eyebrow>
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
        </div>
        {installing && (
          <div className="lt-updates-progress" role="status">
            {percent === null ? "Downloading the update…" : `Downloaded ${percent}% of the update.`}
          </div>
        )}
        {status?.blocked_by && (
          <div className="lt-updates-blocked" role="status">
            {blockerMessage(status.blocked_by)}
          </div>
        )}
        {error && (
          <div className="lt-updates-error" role="alert">
            {error}
          </div>
        )}
      </Card>

      <Card flat>
        <Eyebrow>Automatic checks</Eyebrow>
        <Switch
          checked={status?.check_on_launch ?? false}
          disabled={!status}
          onChange={(next) => void setCheckOnLaunch(next)}
          label="Check for updates when the app starts"
        />
        <div className="lt-dim lt-updates-note">
          This preference is machine-local, like the other settings here; nothing is written into the kit.
        </div>
      </Card>

      {available && status?.notes && (
        <Card flat>
          <Eyebrow>What is in {available}</Eyebrow>
          <MarkdownRenderer content={status.notes} className="lt-updates-notes" />
        </Card>
      )}
    </div>
  );
}
