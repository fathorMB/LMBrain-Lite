import "./CodeIndex.css";
import { useEffect, useState, type ComponentType } from "react";
import {
  codeIndexCheckAgain,
  codeIndexRebuild,
  codeIndexSync,
  getCodeIndexSettings,
  setCodeIndexEnabled,
  setTokensaveBin,
} from "../../lib/commands";
import type { CodeIndexSettings, CodeIndexStatus } from "../../types";
import { Card, Eyebrow, Pill } from "../Shared/Card";
import {
  currentPlatform,
  installOptions,
  needsSetup,
  RELEASES_URL,
  STATE_VIEW,
  useCodeIndexStatus,
  type Platform,
} from "./useCodeIndex";

function message(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

function formatBytes(bytes: number | null): string | null {
  if (bytes === null) return null;
  if (bytes < 1024 * 1024) return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function formatTime(value: string | null): string | null {
  if (!value) return null;
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString();
}

/**
 * The Code Index of the open workspace (0.2.3): its state, the tokensave
 * binary that serves it, and the setup guide when the binary is missing.
 * The app never installs tokensave; it shows the commands.
 */
export function CodeIndexCard({ platform = currentPlatform() }: { platform?: Platform }) {
  const { status, error: loadError, refresh } = useCodeIndexStatus();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const act = async (action: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
      await refresh();
    } catch (reason) {
      setError(message(reason));
    } finally {
      setBusy(false);
    }
  };

  const view = status ? STATE_VIEW[status.state] : null;
  const running = status?.state === "indexing" || status?.state === "syncing";

  return (
    <Card flat className="lt-code-index">
      <div className="lt-code-index-head">
        <div>
          <Eyebrow>Code Index</Eyebrow>
          <h3>tokensave</h3>
        </div>
        {view && <Pill kind={view.pill}>{view.label}</Pill>}
      </div>
      <p className="lt-muted lt-code-index-lede">
        The agents navigate the code and the brain documents through a local index. The app builds it with the tokensave
        that is installed on this machine and registers the <code>tokensave</code> server in <code>.mcp.json</code>.
      </p>

      {(loadError || error) && (
        <div role="alert" className="lt-critbox">
          {error ?? loadError}
        </div>
      )}
      {!status && !loadError && (
        <p role="status" className="lt-dim">
          Reading the Code Index status…
        </p>
      )}

      {status && needsSetup(status) && (
        <SetupGuide status={status} platform={platform} busy={busy} onCheck={() => void act(codeIndexCheckAgain)} />
      )}

      {status && !needsSetup(status) && (
        <StatusDetails status={status} />
      )}

      {status && status.state === "failed" && status.last_error && (
        <details className="lt-code-index-error" open>
          <summary>What tokensave said</summary>
          <pre>{status.last_error}</pre>
        </details>
      )}

      {status && status.workspace && (
        <div className="lt-code-index-actions">
          {status.state !== "disabled" && !needsSetup(status) && (
            <>
              <button type="button" className="lt-btn" disabled={busy || running} onClick={() => void act(codeIndexSync)}>
                Sync now
              </button>
              <button type="button" className="lt-btn lt-btn--ghost" disabled={busy || running} onClick={() => void act(codeIndexRebuild)}>
                Rebuild index
              </button>
            </>
          )}
          {status.enabled_globally && (
            <button
              type="button"
              className="lt-btn lt-btn--ghost"
              disabled={busy}
              onClick={() => void act(() => setCodeIndexEnabled("workspace", !status.enabled_for_workspace))}
            >
              {status.enabled_for_workspace ? "Turn off for this workspace" : "Turn on for this workspace"}
            </button>
          )}
          {!status.enabled_globally && (
            <span className="lt-dim">The Code Index is off for every workspace (Settings → General).</span>
          )}
        </div>
      )}
    </Card>
  );
}

function StatusDetails({ status }: { status: CodeIndexStatus }) {
  const rows: Array<[string, string | null]> = [
    ["Binary", status.binary.executable],
    [
      "Found",
      status.binary.source === "configured"
        ? "Executable (configured)"
        : status.binary.source === "path"
          ? "Executable (on PATH)"
          : status.binary.source === "well-known"
            ? "Executable (usual install location)"
            : null,
    ],
    ["Version", status.binary.version],
    ["Index", status.index.present ? formatBytes(status.index.db_bytes) ?? "present" : "not built"],
    ["Last sync", formatTime(status.last_sync) ?? formatTime(status.index.db_modified)],
    ["Running since", formatTime(status.job_started)],
  ];
  return (
    <>
      <dl className="lt-code-index-facts">
        {rows
          .filter(([, value]) => value)
          .map(([label, value]) => (
            <div key={label}>
              <dt>{label}</dt>
              <dd className="lt-mono">{value}</dd>
            </div>
          ))}
      </dl>
      {status.entry === "foreign" && (
        <p className="lt-code-index-note">
          The <code>tokensave</code> entry in <code>.mcp.json</code> is registered outside LMBrain Lite. The app does not
          change it.
        </p>
      )}
      {status.state === "disabled" && (
        <p className="lt-code-index-note">
          Off for this workspace. The app does not run tokensave here, and <code>.tokensave/</code> stays as it is.
        </p>
      )}
    </>
  );
}

function SetupGuide({
  status,
  platform,
  busy,
  onCheck,
}: {
  status: CodeIndexStatus;
  platform: Platform;
  busy: boolean;
  onCheck: () => void;
}) {
  const outdated = status.state === "binary-outdated";
  return (
    <div className="lt-code-index-setup" aria-label="tokensave setup">
      {outdated ? (
        <p>
          tokensave {status.binary.version} is installed, but this release needs {status.binary.min_version} or later.
          Upgrade it, then select <strong>Check again</strong>.
        </p>
      ) : (
        <p>
          tokensave is not installed on this machine, or the app cannot find it. Install it with one of these commands,
          then select <strong>Check again</strong>. The app does not run installers.
        </p>
      )}
      {status.binary.detail && <p className="lt-dim lt-mono lt-code-index-detail">{status.binary.detail}</p>}

      {outdated ? (
        <CommandBlock label="Upgrade" commands={["tokensave upgrade"]} />
      ) : (
        installOptions(platform).map((option) => (
          <CommandBlock key={option.label} label={option.label} commands={option.commands} />
        ))
      )}
      {!outdated && (
        <p className="lt-dim">
          Prebuilt binaries:{" "}
          <a href={RELEASES_URL} target="_blank" rel="noreferrer">
            the latest tokensave release
          </a>
          . Put the binary on PATH, or give its path below.
        </p>
      )}

      <TokensavePath />

      <div className="lt-code-index-actions">
        <button type="button" className="lt-btn" disabled={busy} onClick={onCheck}>
          {busy ? "Checking…" : "Check again"}
        </button>
      </div>

      <ul className="lt-code-index-cautions">
        <li>
          Do not run <code>tokensave install</code> for this project. LMBrain Lite registers the server itself, and
          <code> install</code> also writes global hooks and rules.
        </li>
        <li>
          tokensave sends an anonymous daily counter of saved tokens. To stop it on this machine, run{" "}
          <code>tokensave disable-upload-counter</code>. The app does not change it.
        </li>
      </ul>
    </div>
  );
}

function CommandBlock({ label, commands }: { label: string; commands: string[] }) {
  const [copied, setCopied] = useState(false);
  const text = commands.join("\n");
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1500);
    } catch {
      setCopied(false);
    }
  };
  return (
    <div className="lt-code-index-command">
      <div className="lt-code-index-command-head">
        <span>{label}</span>
        <button type="button" className="lt-btn lt-btn--ghost" onClick={() => void copy()} aria-label={`Copy: ${label}`}>
          {copied ? "Copied" : "Copy"}
        </button>
      </div>
      <pre>{text}</pre>
    </div>
  );
}

/** The machine's tokensave path. Empty means: PATH, then the usual install locations. */
export function TokensavePath({ onSaved }: { onSaved?: (settings: CodeIndexSettings) => void }) {
  const [settings, setSettings] = useState<CodeIndexSettings | null>(null);
  const [draft, setDraft] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    getCodeIndexSettings()
      .then((value) => alive && setSettings(value))
      .catch((reason) => alive && setError(message(reason)));
    return () => {
      alive = false;
    };
  }, []);

  const value = draft ?? settings?.tokensave_bin ?? "";
  const save = async () => {
    setSaving(true);
    setError(null);
    try {
      const saved = await setTokensaveBin(value.trim() ? value.trim() : null);
      setSettings(saved);
      setDraft(null);
      onSaved?.(saved);
    } catch (reason) {
      setError(message(reason));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="lt-code-index-path">
      <label htmlFor="tokensave-bin">tokensave path on this machine</label>
      <div className="lt-code-index-path-row">
        <input
          id="tokensave-bin"
          className="lt-input lt-input--mono"
          type="text"
          spellCheck={false}
          placeholder="Leave empty to look on PATH and in the usual install locations"
          value={value}
          disabled={settings === null || saving}
          onChange={(event) => setDraft(event.target.value)}
        />
        <button type="button" className="lt-btn" disabled={settings === null || saving} onClick={() => void save()}>
          {saving ? "Saving…" : "Save"}
        </button>
      </div>
      {error && <div role="alert" className="lt-code-index-field-error">{error}</div>}
    </div>
  );
}

/** A small Pulse chip that links the Environment page. Nothing when the Code Index is off. */
export function CodeIndexChip({ onOpen }: { onOpen: () => void }) {
  const { status } = useCodeIndexStatus();
  if (!status || status.state === "disabled" || !status.workspace) return null;
  const view = STATE_VIEW[status.state];
  return (
    <button type="button" className="lt-code-index-chip" onClick={onOpen} aria-label={`Code index: ${view.label}`}>
      <span className="lt-dim">Code index</span>
      <Pill kind={view.pill}>{view.label}</Pill>
    </button>
  );
}

type SwitchComponent = ComponentType<{ checked: boolean; disabled?: boolean; onChange: (next: boolean) => void; label: string }>;

/** Settings → General: the global switch and the machine's tokensave path. */
export function CodeIndexSettingsSection({ Switch }: { Switch: SwitchComponent }) {
  const [settings, setSettings] = useState<CodeIndexSettings | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    getCodeIndexSettings()
      .then((value) => alive && setSettings(value))
      .catch((reason) => alive && setError(message(reason)));
    return () => {
      alive = false;
    };
  }, []);

  const toggle = async (next: boolean) => {
    setError(null);
    try {
      setSettings(await setCodeIndexEnabled("global", next));
    } catch (reason) {
      setError(message(reason));
    }
  };

  return (
    <>
      <div className="lt-setting">
        <div>
          <div className="lt-setting-t">Code index (tokensave)</div>
          <div className="lt-setting-s">
            On by default. The app indexes each workspace with the tokensave on this machine and registers the
            <code> tokensave</code> server for the agents. Off removes only the entry that LMBrain Lite wrote; the index stays.
          </div>
        </div>
        <Switch
          checked={settings?.enabled ?? true}
          disabled={settings === null}
          onChange={(next) => void toggle(next)}
          label="Code index for every workspace"
        />
      </div>
      <TokensavePath onSaved={setSettings} />
      {error && <div role="alert" className="lt-code-index-field-error">{error}</div>}
    </>
  );
}
