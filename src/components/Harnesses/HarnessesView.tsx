import "./HarnessesView.css";
import { Icon } from "../Shared/Icon";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getHarnessSettings, probeHarnesses, setDioramaBin, updateHarness } from "../../lib/commands";
import { CardGrid, PageHeader, PageShell } from "../Shared/PageLayout";
import type { AgentHost, HarnessSettings, HarnessStatus, HarnessUpdateResult } from "../../types";

export function HarnessesView() {
  const { state } = useWorkspace();
  const [statuses, setStatuses] = useState<HarnessStatus[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState<HarnessStatus | null>(null);
  const [updating, setUpdating] = useState<AgentHost | null>(null);
  const [results, setResults] = useState<Partial<Record<AgentHost, HarnessUpdateResult>>>({});
  const [updateErrors, setUpdateErrors] = useState<Partial<Record<AgentHost, string>>>({});
  const [copiedHost, setCopiedHost] = useState<AgentHost | null>(null);
  const [settings, setSettings] = useState<HarnessSettings | null>(null);

  useEffect(() => {
    let cancelled = false;
    getHarnessSettings()
      .then((value) => {
        if (!cancelled) setSettings(value);
      })
      .catch(() => {
        if (!cancelled) setSettings({ diorama_bin: null });
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const loadStatuses = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      setStatuses(await probeHarnesses());
    } catch (error) {
      setLoadError(errorMessage(error, "Unable to inspect local harnesses."));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadStatuses();
  }, [loadStatuses]);

  const runningByHost = useMemo(() => {
    const running: Partial<Record<AgentHost, string[]>> = {};
    for (const session of state.sessions) {
      if (session.status !== "running") continue;
      (running[session.host] ??= []).push(session.label);
    }
    return running;
  }, [state.sessions]);

  const runUpdate = async (status: HarnessStatus) => {
    setConfirming(null);
    setUpdating(status.host);
    setUpdateErrors((current) => ({ ...current, [status.host]: undefined }));
    try {
      const result = await updateHarness({ host: status.host });
      setResults((current) => ({ ...current, [status.host]: result }));
      setStatuses((current) => current.map((item) => item.host === status.host ? result.after : item));
    } catch (error) {
      setUpdateErrors((current) => ({
        ...current,
        [status.host]: errorMessage(error, `Unable to update ${status.label}.`),
      }));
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

  return (
    <PageShell archetype="dense">
      <PageHeader
        title="Local Harnesses"
        description="User-level agent CLIs available to LMBrain Lite. Updates are manual, use each harness's supported self-updater, and never modify project files."
        actions={
          <button type="button" onClick={() => void loadStatuses()} disabled={loading || updating !== null} className="lt-btn lt-harnesses-view-secondary-button-style">
            <Icon name="refresh" size={15} className={`${loading ? " lmbrain-loading-spinner" : ""}`} />
            Reprobe
          </button>
        }
      />

        <div role="note" className="lt-harnesses-view-1">
          <Icon name="shield" size={16} className="lt-harnesses-view-2"  />
          LMBrain Lite never updates these tools automatically. A confirmed update may access the network and change software in your user profile. Matching running sessions must be closed first.
        </div>

        {loadError && <div role="alert" className="lt-harnesses-view-error-banner-style">{loadError}</div>}

        {loading && statuses.length === 0 ? (
          <div role="status" className="lt-harnesses-view-7">
            Inspecting local harnesses...
          </div>
        ) : (
          <CardGrid minColumnWidth={420}>
            {statuses.map((status) => (
              <HarnessCard
                key={status.host}
                status={status}
                runningSessions={runningByHost[status.host] ?? []}
                updating={updating === status.host}
                anotherUpdateRunning={updating !== null && updating !== status.host}
                result={results[status.host]}
                error={updateErrors[status.host]}
                copied={copiedHost === status.host}
                onUpdate={() => setConfirming(status)}
                onCopyInstall={() => void copyInstallCommand(status)}
                settings={settings}
                onSettingsChange={(next) => {
                  setSettings(next);
                  void loadStatuses();
                }}
              />
            ))}
          </CardGrid>
        )}

      {confirming && (
        <UpdateConfirmation
          status={confirming}
          onCancel={() => setConfirming(null)}
          onConfirm={() => void runUpdate(confirming)}
        />
      )}
    </PageShell>
  );
}

function HarnessCard({
  status,
  runningSessions,
  updating,
  anotherUpdateRunning,
  result,
  error,
  copied,
  onUpdate,
  onCopyInstall,
  settings,
  onSettingsChange,
}: {
  status: HarnessStatus;
  runningSessions: string[];
  updating: boolean;
  anotherUpdateRunning: boolean;
  result?: HarnessUpdateResult;
  error?: string;
  copied: boolean;
  onUpdate: () => void;
  onCopyInstall: () => void;
  settings: HarnessSettings | null;
  onSettingsChange: (settings: HarnessSettings) => void;
}) {
  const presentation = statusPresentation(status.state);
  const blocked = runningSessions.length > 0;
  return (
    <section className="lt-card lt-card--flat lt-harnesses-view-8" data-state={status.state}>
      <div className="lt-harnesses-view-9">
        <div>
          <div className="lt-harnesses-view-10">{status.label}</div>
          <div className="lt-harnesses-view-11">
            <span aria-hidden="true" className="lt-harnesses-view-12" />
            {presentation.label}
          </div>
        </div>
        {status.version && <span className="lt-harnesses-view-13">{status.version}</span>}
      </div>

      <div className="lt-harnesses-view-14">
        <Detail
          label={status.binary_source === "configured" ? "Executable (configured)" : "Executable (on PATH)"}
          value={status.executable ?? "Not found"}
          mono
        />
        <Detail label="Last checked" value={formatProbeTime(status.probed_at)} />
        {status.detail && <div role={status.state === "error" ? "alert" : undefined} className={["lt-harnesses-view-17", (status.state === "error" ? "lt-harnesses-view-15" : "lt-harnesses-view-16")].filter(Boolean).join(" ")} >{status.detail}</div>}
        {blocked && (
          <div role="alert" className="lt-harnesses-view-18">
            Close running session{runningSessions.length === 1 ? "" : "s"}: {runningSessions.join(", ")}
          </div>
        )}
        {error && <div role="alert" className="lt-harnesses-view-19">{error}</div>}
        {result && <UpdateResultDetails result={result} />}
        {status.host === "diorama" && (
          <DioramaPath settings={settings} onSaved={onSettingsChange} />
        )}
      </div>

      {status.state === "installed" && !status.self_updatable ? (
        <div role="note" className="lt-harness-manual-update">
          <Icon name="shield" size={14} />
          LMBrain Lite does not update {status.label}. Update it where you installed it:{" "}
          <span className="lt-harnesses-view-34">{status.install_command}</span>
        </div>
      ) : status.state === "installed" ? (
        <button type="button" disabled={blocked || updating || anotherUpdateRunning} onClick={onUpdate} className={["lt-btn lt-btn--primary lt-harnesses-view-22", (blocked || anotherUpdateRunning ? "lt-harnesses-view-20" : "lt-harnesses-view-21")].filter(Boolean).join(" ")} >
          <Icon name={updating ? "progress_activity" : "system_update_alt"} size={15} className={`${updating ? " lmbrain-loading-spinner" : ""}`} />
          {updating ? "Updating..." : blocked ? "Close sessions first" : "Check & update"}
        </button>
      ) : (
        <div className="lt-harnesses-view-23">
          <button type="button" onClick={onCopyInstall} className="lt-btn lt-harnesses-view-24">
            <Icon name={copied ? "check" : "content_copy"} size={14} />
            {copied ? "Copied" : "Copy install command"}
          </button>
          <a href={status.install_url} target="_blank" rel="noreferrer" aria-label={`Open ${status.label} installation guide`} className="lt-btn lt-harnesses-view-25">
            <Icon name="open_in_new" size={15} />
          </a>
        </div>
      )}
    </section>
  );
}

// Diorama lives in a virtual environment and is frequently not on PATH, so
// the machine can name it once. An empty value clears the path and PATH is
// the fallback again (#20).
function DioramaPath({
  settings,
  onSaved,
}: {
  settings: HarnessSettings | null;
  onSaved: (settings: HarnessSettings) => void;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const value = draft ?? settings?.diorama_bin ?? "";

  const save = async () => {
    setSaving(true);
    setError(null);
    try {
      onSaved(await setDioramaBin(value.trim() ? value.trim() : null));
      setDraft(null);
    } catch (reason) {
      setError(errorMessage(reason, "Could not save the Diorama path."));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="lt-harness-path">
      <label htmlFor="diorama-bin">Diorama path on this machine</label>
      <div className="lt-harness-path-row">
        <input
          id="diorama-bin"
          className="lt-input lt-input--mono"
          type="text"
          spellCheck={false}
          placeholder="Leave empty to resolve `diorama` on PATH"
          value={value}
          disabled={settings === null || saving}
          onChange={(event) => setDraft(event.target.value)}
        />
        <button type="button" className="lt-btn" disabled={settings === null || saving} onClick={() => void save()}>
          {saving ? "Saving…" : "Save"}
        </button>
      </div>
      {error && <div role="alert" className="lt-harnesses-view-19">{error}</div>}
    </div>
  );
}

function UpdateResultDetails({ result }: { result: HarnessUpdateResult }) {
  const label = result.success
    ? result.already_current ? "Already up to date" : "Update verified"
    : result.timed_out ? "Update timed out" : "Update failed";
  return (
    <details className="lt-harnesses-view-26">
      <summary className={`lt-harnesses-view-27 ${result.success ? "lt-harnesses-view-success" : "lt-harnesses-view-failure"}`}>{label}</summary>
      <div className="lt-harnesses-view-28">
        <div>{result.before.version ?? "unknown"} → {result.after.version ?? "unknown"}</div>
        {(result.stdout || result.stderr) && (
          <pre className="lt-harnesses-view-29">
            {[result.stdout, result.stderr].filter(Boolean).join("\n")}
          </pre>
        )}
      </div>
    </details>
  );
}

function UpdateConfirmation({ status, onCancel, onConfirm }: { status: HarnessStatus; onCancel: () => void; onConfirm: () => void }) {
  return (
    <div role="presentation" className="lt-harnesses-view-30">
      <div role="dialog" aria-modal="true" aria-labelledby="harness-update-title" className="lt-harnesses-view-31">
        <h2 id="harness-update-title" className="lt-harnesses-view-32">Update {status.label}?</h2>
        <p className="lt-harnesses-view-33">
          This runs the harness&apos;s own self-updater against <span className="lt-harnesses-view-34">{status.executable}</span>. It may access the network and replace software in your user profile.
        </p>
        <div className="lt-harnesses-view-35">
          LMBrain Lite will not elevate privileges, run arbitrary package-manager commands, or modify the workspace. Do not close the app until the updater finishes.
        </div>
        <div className="lt-harnesses-view-36">
          <button type="button" onClick={onCancel} className="lt-btn lt-harnesses-view-secondary-button-style">Cancel</button>
          <button type="button" onClick={onConfirm} className="lt-btn lt-btn--primary lt-harnesses-view-22">Confirm update</button>
        </div>
      </div>
    </div>
  );
}

function Detail({ label, value, mono }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="lt-harnesses-view-37">
      <div className="lt-harnesses-view-38">{label}</div>
      <div title={value} className={["lt-harnesses-view-39", (mono ? "lt-harnesses-view-34" : "")].filter(Boolean).join(" ")} >{value}</div>
    </div>
  );
}

function statusPresentation(state: HarnessStatus["state"]) {
  if (state === "installed") return { label: "Installed", color: "#46b07d" };
  if (state === "missing") return { label: "Not installed", color: "#8f8896" };
  return { label: "Probe error", color: "#e0584a" };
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
