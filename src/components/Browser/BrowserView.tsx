import "./BrowserView.css";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import { browserStart, browserStatus, browserStop, getHarnessApprovalStatus, planHarnessConfiguration } from "../../lib/commands";
import type { BrowserFramePayload, BrowserStatus } from "../../types";
import { Card, Empty, Eyebrow, Pill } from "../Shared/Card";
import { PageHeader, PageShell } from "../Shared/PageLayout";

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string" && value.trim()) return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}

const STATE_LABEL: Record<BrowserStatus["state"], string> = {
  "not-started": "Not started",
  starting: "Starting",
  running: "Running",
  stopped: "Stopped",
};

const STATE_KIND: Record<BrowserStatus["state"], string> = {
  "not-started": "neutral",
  starting: "proposed",
  running: "active",
  stopped: "warn",
};

/** Whether an approved manifest declares the app-hosted capability; `null` while unknown. */
async function appHostedApproved(): Promise<boolean | null> {
  try {
    const approval = await getHarnessApprovalStatus();
    if (approval.state !== "approved") return false;
    const plan = await planHarnessConfiguration();
    return plan.hosts.some((host) => host.host === "claude-code" && host.effective.browser_mcp?.mode === "app-hosted");
  } catch {
    return null;
  }
}

/**
 * The agent's Chromium, mirrored live (#16). Read-only: the operator watches
 * and can stop the browser; no input is forwarded to the page. Frames are
 * JPEG pixels painted on a canvas over the existing IPC, so nothing remote
 * ever loads in the app window.
 */
export function BrowserView() {
  const [status, setStatus] = useState<BrowserStatus | null>(null);
  const [approved, setApproved] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [frameSize, setFrameSize] = useState<{ width: number; height: number } | null>(null);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  const refresh = useCallback(async () => {
    try {
      setStatus(await browserStatus());
    } catch (reason) {
      setError(errorMessage(reason, "Unable to read the browser state."));
    }
    setApproved(await appHostedApproved());
  }, []);

  useEffect(() => {
    // Off the synchronous effect path: the first status arrives from IPC.
    void Promise.resolve().then(() => refresh());
  }, [refresh]);

  useEffect(() => {
    const unlistenStatus = listen<BrowserStatus>("browser-status", (event) => setStatus(event.payload)).catch(() => () => {});
    const unlistenFrame = listen<BrowserFramePayload>("browser-frame", (event) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      const image = new Image();
      image.onload = () => {
        if (canvas.width !== image.width || canvas.height !== image.height) {
          canvas.width = image.width;
          canvas.height = image.height;
          setFrameSize({ width: image.width, height: image.height });
        }
        canvas.getContext("2d")?.drawImage(image, 0, 0);
      };
      image.src = `data:image/jpeg;base64,${event.payload.data}`;
    }).catch(() => () => {});
    return () => {
      unlistenStatus.then((fn) => fn());
      unlistenFrame.then((fn) => fn());
    };
  }, []);

  const run = async (action: () => Promise<BrowserStatus>) => {
    setBusy(true);
    setError(null);
    try {
      setStatus(await action());
    } catch (reason) {
      setError(errorMessage(reason, "The browser could not be controlled."));
    } finally {
      setBusy(false);
    }
  };

  const running = status?.state === "running";

  return (
    <PageShell archetype="dense">
      <PageHeader
        title="Browser"
        actions={
          <>
            {running || status?.state === "starting" ? (
              <button type="button" className="lt-btn lt-btn--danger" disabled={busy} onClick={() => void run(browserStop)}>
                Stop browser
              </button>
            ) : (
              <button type="button" className="lt-btn lt-btn--primary" disabled={busy || approved === false} onClick={() => void run(browserStart)}>
                Start browser
              </button>
            )}
          </>
        }
      />

      {approved === false && (
        <Card flat className="lt-browser-absent" role="note">
          <Eyebrow>Nothing to show yet</Eyebrow>
          <p className="lt-muted" style={{ fontSize: 13 }}>
            The agent browses through the Playwright MCP it already has. To watch it here, the harness manifest must declare the browser capability in <code>app-hosted</code> mode
            under Claude Code, and that manifest must be approved and applied on this machine. Then LMBrain Lite starts the same Chromium the provider would have used and mirrors it
            on this page.
          </p>
          <pre className="lt-browser-snippet">{`"browser_mcp": { "provider": "playwright", "mode": "app-hosted", "headed": true }`}</pre>
          <p className="lt-dim" style={{ fontSize: 12 }}>
            Ask the lead to set it with <code>harness_config_set</code>, approve the digest, and apply. The <code>isolated</code> mode keeps working as before and stays the default; it
            simply has no window here.
          </p>
        </Card>
      )}

      <div className="lt-browser-grid">
        <Card flat noTrace className="lt-browser-stage">
          <div className="lt-browser-bar">
            <Pill kind={STATE_KIND[status?.state ?? "not-started"]}>{STATE_LABEL[status?.state ?? "not-started"]}</Pill>
            <span className="lt-mono lt-browser-url" title={status?.url ?? ""}>
              {status?.url ?? (running ? "about:blank" : "")}
            </span>
            {status?.title && <span className="lt-dim lt-browser-title">{status.title}</span>}
          </div>
          <div className="lt-browser-canvas-wrap">
            <canvas ref={canvasRef} className="lt-browser-canvas" aria-label="Live view of the agent's browser" hidden={!running} />
            {!running && (
              <Empty>
                {status?.state === "starting"
                  ? "Chromium is starting…"
                  : status?.reason
                    ? status.reason
                    : approved
                      ? "Not started. The browser starts on demand with a native Claude session, or with Start browser."
                      : "No live frame."}
              </Empty>
            )}
          </div>
          <div className="lt-dim lt-browser-note">
            Read-only mirror{frameSize ? ` · ${frameSize.width}×${frameSize.height}` : ""}. No clicks or keys are forwarded; take-over is a later release.
            {status?.headed === false ? " Headless: the window exists only here." : ""}
          </div>
          {error && (
            <div className="lt-critbox" role="alert">
              {error}
            </div>
          )}
        </Card>

        <Card flat className="lt-browser-side">
          <Eyebrow>State</Eyebrow>
          <dl className="lt-kv">
            <dt>Browser</dt>
            <dd>{STATE_LABEL[status?.state ?? "not-started"]}</dd>
            <dt>Why</dt>
            <dd>{status?.reason ?? "—"}</dd>
            <dt>Mode</dt>
            <dd>{status?.headed === false ? "headless" : "headed"} · isolated profile, loopback CDP</dd>
            <dt>Workspace</dt>
            <dd className="lt-mono" style={{ overflowWrap: "anywhere" }}>
              {status?.workspace ?? "—"}
            </dd>
          </dl>
          <Eyebrow style={{ marginTop: 14 }}>Visited this session · {status?.history.length ?? 0}</Eyebrow>
          {status && status.history.length > 0 ? (
            <ol className="lt-browser-history">
              {[...status.history].reverse().map((entry, index) => (
                <li key={`${entry.at}-${index}`}>
                  <span className="lt-mono lt-dim">{entry.at}</span>
                  <span className="lt-browser-history-url" title={entry.url}>
                    {entry.title || entry.url}
                  </span>
                </li>
              ))}
            </ol>
          ) : (
            <Empty>Nothing visited yet.</Empty>
          )}
        </Card>
      </div>
    </PageShell>
  );
}
