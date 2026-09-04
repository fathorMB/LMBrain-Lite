import { useCallback, useEffect, useState } from "react";
import { getHarnessApprovalStatus, getHarnessDrift, planHarnessConfiguration } from "../../lib/commands";
import type { HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry } from "../../types";
import { Card, Empty, Eyebrow, Pill } from "../Shared/Card";

const HOST_LABELS: Record<string, string> = { "claude-code": "Claude Code", codex: "Codex", pi: "Pi" };

/**
 * Read-only view of the harness manifest: approval state, the native-file
 * plan per host, and drift. Every mutation is an agent action through the
 * `harness_*` MCP tools and is intentionally unavailable here.
 */
export function EnvironmentView() {
  const [approval, setApproval] = useState<HarnessApprovalStatus | null>(null);
  const [plan, setPlan] = useState<HarnessConfigurationPlan | null>(null);
  const [drift, setDrift] = useState<HarnessDriftEntry[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    setBusy(true);
    setError(null);
    try {
      const status = await getHarnessApprovalStatus();
      setApproval(status);
      if (status.state === "unconfigured") {
        setPlan(null);
        setDrift([]);
      } else {
        setPlan(await planHarnessConfiguration());
        setDrift(await getHarnessDrift());
      }
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => void refresh(), 0);
    return () => window.clearTimeout(timer);
  }, [refresh]);

  const approvalKind = approval?.state === "approved" ? "approved" : approval?.state === "stale" ? "warn" : approval?.state === "approval-required" ? "proposed" : "neutral";

  return (
    <div style={{ height: "100%", overflow: "auto", padding: "24px 26px 40px" }} className="lt-stack">
      <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
        <span className="lt-dim" style={{ fontSize: 12.5, maxWidth: "70ch" }}>
          Read-only. The agent manages the manifest with the <code>harness_*</code> MCP tools: approve, apply, revoke. This page never writes anything.
        </span>
        <button type="button" className="lt-btn" onClick={() => void refresh()} disabled={busy} style={{ marginLeft: "auto" }}>
          Refresh
        </button>
      </div>

      {error && (
        <div role="alert" className="lt-critbox">
          {error}
        </div>
      )}
      {busy && !approval && (
        <p role="status" className="lt-dim" style={{ fontSize: 12.5 }}>
          Loading environment status…
        </p>
      )}

      {approval?.state === "unconfigured" && (
        <Card dashed flat>
          <h3>No harness manifest</h3>
          <p className="lt-muted" style={{ fontSize: 13, margin: "4px 0 0" }}>
            This project has not opted into governed harness configuration. The agent can create <code>.lmbrain-lite/HARNESSES.json</code> with{" "}
            <code>harness_config_validate</code> and <code>harness_config_set</code>.
          </p>
        </Card>
      )}

      {approval && approval.state !== "unconfigured" && (
        <>
          <div className="lt-grid lt-g21">
            <Card>
              <Eyebrow>Approval</Eyebrow>
              <div style={{ display: "flex", gap: 10, alignItems: "center" }}>
                <Pill kind={approvalKind}>{approval.state}</Pill>
                <span className="lt-mono lt-dim" style={{ fontSize: 11.5, overflowWrap: "anywhere" }}>
                  {approval.manifest_digest ?? "no digest"}
                </span>
              </div>
              <dl className="lt-kv" style={{ marginTop: 12 }}>
                <dt>Approved digest</dt>
                <dd>{approval.approved_digest ?? "None"}</dd>
                <dt>Approved at</dt>
                <dd>{approval.approved_at ?? "Not approved"}</dd>
                <dt>Approved by</dt>
                <dd>{approval.approved_by ?? "—"}</dd>
              </dl>
            </Card>
            <Card>
              <Eyebrow>Drift</Eyebrow>
              {drift.length === 0 ? (
                <Empty>No drift. Applied files match the disk.</Empty>
              ) : (
                <div className="lt-list">
                  {drift.map((entry) => (
                    <div className="lt-item" key={entry.path}>
                      <Pill kind="warn">{entry.state}</Pill>
                      <div className="lt-item-grow lt-mono" style={{ fontSize: 12 }}>
                        {entry.path}
                      </div>
                    </div>
                  ))}
                </div>
              )}
              {plan?.has_conflicts && (
                <div className="lt-critbox" role="alert" style={{ marginTop: 10 }}>
                  Native configuration conflicts exist. The agent must resolve them before approval or apply.
                </div>
              )}
            </Card>
          </div>

          <div className="lt-grid lt-g3e">
            {plan?.hosts.map((host) => (
              <Card key={host.host}>
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                  <h3>{HOST_LABELS[host.host] ?? host.host}</h3>
                  <Pill kind={host.ready ? "done" : "warn"}>{host.ready ? "ready" : "needs attention"}</Pill>
                </div>
                <div className="lt-muted" style={{ fontSize: 12.5, marginTop: 6 }}>
                  {host.supported_capabilities.length ? `Capabilities: ${host.supported_capabilities.join(", ")}` : "No extra capabilities"}
                </div>
                {host.lsp && (
                  <div className="lt-dim" style={{ fontSize: 12, marginTop: 4 }}>
                    LSP: {host.lsp.state} · prerequisite {host.lsp.prerequisite_ready ? "ready" : "missing"}
                  </div>
                )}
                {host.browser_mcp && (
                  <div style={{ fontSize: 12, marginTop: 4, color: host.browser_mcp.state === "prerequisite-ready" ? "var(--good)" : "var(--warn)" }}>
                    Browser MCP ({host.browser_mcp.provider}): {host.browser_mcp.state} · {host.browser_mcp.detail}
                  </div>
                )}
                {host.tools.length > 0 && (
                  <div style={{ marginTop: 8, display: "flex", flexDirection: "column", gap: 2 }}>
                    {host.tools.map((tool) => (
                      <div key={tool.tool} className="lt-mono" style={{ fontSize: 11.5, color: tool.available ? "var(--good)" : "var(--warn)" }}>
                        {tool.tool}: {tool.available ? "available" : "missing"}
                      </div>
                    ))}
                  </div>
                )}
                {host.native_files.map((file) => (
                  <div key={file.path} style={{ marginTop: 8, padding: 8, borderRadius: 7, background: "rgba(128,168,196,.05)", fontSize: 12 }}>
                    <Pill kind={file.action === "conflicted" ? "crit" : file.action === "preserved" ? "neutral" : "approved"}>{file.action}</Pill>{" "}
                    <span className="lt-mono">{file.path}</span>
                    <div className="lt-dim" style={{ marginTop: 4 }}>
                      {file.detail}
                    </div>
                  </div>
                ))}
              </Card>
            ))}
          </div>
        </>
      )}
    </div>
  );
}
