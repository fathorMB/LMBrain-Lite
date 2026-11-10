import "./HarnessesView.css";
import { useCallback, useEffect, useState } from "react";
import { probeHarnesses, updateHarness } from "../../lib/commands";
import type { AgentHost, HarnessStatus, HarnessUpdateResult } from "../../types";
import { Icon } from "../Shared/Icon";
import { EmptyState, ProgressRing, Skeleton } from "../Viz";

const STATE = {
  installed: { label: "Installed", value: 1, color: "var(--good)", icon: "check" },
  missing: { label: "Not installed", value: 0, color: "var(--dim)", icon: "remove" },
  error: { label: "Probe error", value: 0.5, color: "var(--crit)", icon: "warning" },
} as const;

/** Settings → Harnesses (#51): one tile for each agent host, with its probe, its version, the install hint and the update. */
export function HarnessesView() {
  const [statuses, setStatuses] = useState<HarnessStatus[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<HarnessStatus | null>(null);
  const [updating, setUpdating] = useState<AgentHost | null>(null);
  const [results, setResults] = useState<Partial<Record<AgentHost, HarnessUpdateResult>>>({});
  const [updateErrors, setUpdateErrors] = useState<Partial<Record<AgentHost, string>>>({});
  const [copiedHost, setCopiedHost] = useState<AgentHost | null>(null);

  const loadStatuses = useCallback(async () => {
    try {
      setStatuses(await probeHarnesses());
      setLoadError(null);
    } catch (error) {
      setLoadError(errorMessage(error, "Unable to inspect local harnesses."));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadStatuses();
  }, [loadStatuses]);

  const reprobe = () => {
    setLoading(true);
    void loadStatuses();
  };

  const runUpdate = async (status: HarnessStatus) => {
    setConfirming(null);
    setUpdating(status.host);
    setUpdateErrors((current) => ({ ...current, [status.host]: undefined }));
    try {
      const result = await updateHarness({ host: status.host });
      setResults((current) => ({ ...current, [status.host]: result }));
      setStatuses((current) => current.map((item) => (item.host === status.host ? result.after : item)));
    } catch (error) {
      setUpdateErrors((current) => ({ ...current, [status.host]: errorMessage(error, `Unable to update ${status.label}.`) }));
    } finally {
      setUpdating(null);
    }
  };

  const copyInstallCommand = async (status: HarnessStatus) => {
    try {
      await navigator.clipboard.writeText(status.install_command);
      setCopiedHost(status.host);
      setTimeout(() => setCopiedHost(null), 1800);
    } catch {
      setUpdateErrors((current) => ({ ...current, [status.host]: "Could not copy the install command." }));
    }
  };

  const installed = statuses.filter((status) => status.state === "installed").length;

  return (
    <div className="lt-hosts">
      <header className="lt-hosts-head">
        <div role="note" className="lt-hosts-note">
          <Icon name="shield" size={15} />
          <span>LMBrain Lite never updates these tools automatically. A confirmed update may access the network and change software in your user profile. It never changes the project files.</span>
        </div>
        <button type="button" className="lt-btn" onClick={reprobe} disabled={loading || updating !== null}>
          <Icon name="refresh" size={14} className={loading ? "lmbrain-loading-spinner" : undefined} />
          Reprobe
        </button>
      </header>

      {loadError && (
        <div role="alert" className="lt-critbox">
          {loadError}
        </div>
      )}

      {loading && statuses.length === 0 ? (
        <Skeleton variant="block" height={180} label="Inspecting local harnesses" />
      ) : statuses.length === 0 ? (
        <EmptyState compact title="No harness to show" hint="The probe returned no host. Select Reprobe." />
      ) : (
        <>
          <p className="lt-dim lt-hosts-summary">
            {installed} of {statuses.length} hosts installed on this machine.
          </p>
          <div className="lt-hosts-grid lt-stagger">
            {statuses.map((status) => (
              <HarnessCard
                key={status.host}
                status={status}
                updating={updating === status.host}
                anotherUpdateRunning={updating !== null && updating !== status.host}
                result={results[status.host]}
                error={updateErrors[status.host]}
                copied={copiedHost === status.host}
                onUpdate={() => setConfirming(status)}
                onCopyInstall={() => void copyInstallCommand(status)}
              />
            ))}
          </div>
        </>
      )}

      {confirming && <UpdateConfirmation status={confirming} onCancel={() => setConfirming(null)} onConfirm={() => void runUpdate(confirming)} />}
    </div>
  );
}

function HarnessCard({
  status,
  updating,
  anotherUpdateRunning,
  result,
  error,
  copied,
  onUpdate,
  onCopyInstall,
}: {
  status: HarnessStatus;
  updating: boolean;
  anotherUpdateRunning: boolean;
  result?: HarnessUpdateResult;
  error?: string;
  copied: boolean;
  onUpdate: () => void;
  onCopyInstall: () => void;
}) {
  const view = STATE[status.state] ?? STATE.error;
  return (
    <section className={`lt-host lt-host--${status.state}`} data-state={status.state} aria-label={`${status.label}: ${view.label}${status.version ? `, version ${status.version}` : ""}`}>
      <header className="lt-host-head">
        <ProgressRing value={view.value} color={view.color} size={52} thickness={5} ariaLabel={`${status.label} ${view.label}`}>
          <Icon name={view.icon} size={16} />
        </ProgressRing>
        <div className="lt-host-titles">
          <div className="lt-host-name">{status.label}</div>
          <div className="lt-host-state">{view.label}</div>
        </div>
        {status.version && <span className="lt-host-version">{status.version}</span>}
      </header>

      <dl className="lt-host-facts">
        <div>
          <dt>Executable (on PATH)</dt>
          <dd title={status.executable ?? "Not found"} className="lt-mono">
            {status.executable ?? "Not found"}
          </dd>
        </div>
        <div>
          <dt>Last checked</dt>
          <dd>{formatProbeTime(status.probed_at)}</dd>
        </div>
      </dl>
      {status.detail && (
        <div role={status.state === "error" ? "alert" : undefined} className={`lt-host-detail${status.state === "error" ? " is-error" : ""}`}>
          {status.detail}
        </div>
      )}
      {error && (
        <div role="alert" className="lt-critbox">
          {error}
        </div>
      )}
      {updating && (
        <div className="lt-host-progress" role="status" aria-label={`Updating ${status.label}`}>
          <span className="lt-host-progress-bar" aria-hidden="true" />
          <span>Running the updater of {status.label}…</span>
        </div>
      )}
      {result && <UpdateResultDetails result={result} />}

      <footer className="lt-host-actions">
        {status.state === "installed" && !status.self_updatable ? (
          <div role="note" className="lt-host-manual">
            <Icon name="shield" size={14} />
            <span>
              LMBrain Lite does not update {status.label}. Update it where you installed it: <code>{status.install_command}</code>
            </span>
          </div>
        ) : status.state === "installed" ? (
          <button type="button" className="lt-btn lt-btn--primary" disabled={updating || anotherUpdateRunning} onClick={onUpdate}>
            <Icon name={updating ? "refresh" : "download"} size={14} className={updating ? "lmbrain-loading-spinner" : undefined} />
            {updating ? "Updating..." : "Check & update"}
          </button>
        ) : (
          <>
            <code className="lt-host-install">{status.install_command}</code>
            <button type="button" className="lt-btn" onClick={onCopyInstall}>
              <Icon name={copied ? "check" : "content_copy"} size={14} />
              {copied ? "Copied" : "Copy install command"}
            </button>
            <a href={status.install_url} target="_blank" rel="noreferrer" aria-label={`Open ${status.label} installation guide`} className="lt-btn lt-btn--ghost lt-btn--icon">
              <Icon name="open_in_new" size={14} />
            </a>
          </>
        )}
      </footer>
    </section>
  );
}

function UpdateResultDetails({ result }: { result: HarnessUpdateResult }) {
  const label = result.success ? (result.already_current ? "Already up to date" : "Update verified") : result.timed_out ? "Update timed out" : "Update failed";
  return (
    <details className={`lt-host-result${result.success ? " is-ok" : " is-bad"}`}>
      <summary>{label}</summary>
      <div className="lt-host-result-body">
        <div className="lt-mono">
          {result.before.version ?? "unknown"} → {result.after.version ?? "unknown"}
        </div>
        {(result.stdout || result.stderr) && <pre>{[result.stdout, result.stderr].filter(Boolean).join("\n")}</pre>}
      </div>
    </details>
  );
}

function UpdateConfirmation({ status, onCancel, onConfirm }: { status: HarnessStatus; onCancel: () => void; onConfirm: () => void }) {
  return (
    <div role="presentation" className="lt-host-overlay">
      <div role="dialog" aria-modal="true" aria-labelledby="harness-update-title" className="lt-host-dialog">
        <h2 id="harness-update-title">Update {status.label}?</h2>
        <p>
          This runs the own self-updater of the harness against <code>{status.executable}</code>. It may access the network and replace software in your user profile.
        </p>
        <div className="lt-host-dialog-note">LMBrain Lite will not elevate privileges, run arbitrary package-manager commands, or modify the workspace. Do not close the app until the updater finishes.</div>
        <div className="lt-host-dialog-actions">
          <button type="button" onClick={onCancel} className="lt-btn lt-btn--ghost">
            Cancel
          </button>
          <button type="button" onClick={onConfirm} className="lt-btn lt-btn--primary">
            Confirm update
          </button>
        </div>
      </div>
    </div>
  );
}

function formatProbeTime(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

function errorMessage(error: unknown, fallback: string) {
  if (typeof error === "string" && error.trim()) return error;
  if (error instanceof Error && error.message) return error.message;
  return fallback;
}
