import "./EnvironmentView.css";
import { useCallback, useEffect, useState } from "react";
import { getHarnessApprovalStatus, getHarnessDrift, planHarnessConfiguration } from "../../lib/commands";
import type { HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry } from "../../types";
import { Card, Empty, Eyebrow, Pill } from "../Shared/Card";
import { CodeIndexCard } from "../CodeIndex/CodeIndexCard";

const HOST_LABELS: Record<string, string> = { "claude-code": "Claude Code", codex: "Codex" };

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
    <div  className={["lt-stack", "lt-environment-view-1"].filter(Boolean).join(" ")}>
      <div className="lt-environment-view-2">
        <span className={["lt-dim", "lt-environment-view-3"].filter(Boolean).join(" ")} >
          The harness manifest is read-only here. The agent manages it with the <code>harness_*</code> MCP tools: approve, apply, revoke.
        </span>
        <button type="button" className={["lt-btn", "lt-environment-view-4"].filter(Boolean).join(" ")} onClick={() => void refresh()} disabled={busy} >
          Refresh
        </button>
      </div>

      <CodeIndexCard />

      {error && (
        <div role="alert" className="lt-critbox">
          {error}
        </div>
      )}
      {busy && !approval && (
        <p role="status" className={["lt-dim", "lt-environment-view-5"].filter(Boolean).join(" ")} >
          Loading environment status…
        </p>
      )}

      {approval?.state === "unconfigured" && (
        <Card dashed flat>
          <h3>No harness manifest</h3>
          <p className={["lt-muted", "lt-environment-view-6"].filter(Boolean).join(" ")} >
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
              <div className="lt-environment-view-7">
                <Pill kind={approvalKind}>{approval.state}</Pill>
                <span className={["lt-mono lt-dim", "lt-environment-view-8"].filter(Boolean).join(" ")} >
                  {approval.manifest_digest ?? "no digest"}
                </span>
              </div>
              <dl className={["lt-kv", "lt-environment-view-9"].filter(Boolean).join(" ")} >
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
                      <div className={["lt-item-grow lt-mono", "lt-environment-view-10"].filter(Boolean).join(" ")} >
                        {entry.path}
                      </div>
                    </div>
                  ))}
                </div>
              )}
              {plan?.has_conflicts && (
                <div className={["lt-critbox", "lt-environment-view-11"].filter(Boolean).join(" ")} role="alert">
                  Native configuration conflicts exist. The agent must resolve them before approval or apply.
                </div>
              )}
            </Card>
          </div>

          <div className="lt-grid lt-g3e">
            {plan?.hosts.map((host) => (
              <Card key={host.host}>
                <div className="lt-environment-view-12">
                  <h3>{HOST_LABELS[host.host] ?? host.host}</h3>
                  <Pill kind={host.ready ? "done" : "warn"}>{host.ready ? "ready" : "needs attention"}</Pill>
                </div>
                <div className={["lt-muted", "lt-environment-view-13"].filter(Boolean).join(" ")} >
                  {host.supported_capabilities.length ? `Capabilities: ${host.supported_capabilities.join(", ")}` : "No extra capabilities"}
                </div>
                {host.lsp && (
                  <div className={["lt-dim", "lt-environment-view-14"].filter(Boolean).join(" ")} >
                    LSP: {host.lsp.state} · prerequisite {host.lsp.prerequisite_ready ? "ready" : "missing"}
                  </div>
                )}
                {host.browser_mcp && (
                  <div className={["lt-environment-view-14", (host.browser_mcp.state === "prerequisite-ready" ? "lt-environment-view-15" : "lt-environment-view-16")].filter(Boolean).join(" ")} >
                    Browser MCP ({host.browser_mcp.provider}): {host.browser_mcp.state} · {host.browser_mcp.detail}
                  </div>
                )}
                {host.tools.length > 0 && (
                  <div className="lt-environment-view-17">
                    {host.tools.map((tool) => (
                      <div key={tool.tool} className={["lt-mono", "lt-environment-view-18", (tool.available ? "lt-environment-view-15" : "lt-environment-view-16")].filter(Boolean).join(" ")} >
                        {tool.tool}: {tool.available ? "available" : "missing"}
                      </div>
                    ))}
                  </div>
                )}
                {host.native_files.map((file) => (
                  <div key={file.path} className="lt-environment-view-19">
                    <Pill kind={file.action === "conflicted" ? "crit" : file.action === "preserved" ? "neutral" : "approved"}>{file.action}</Pill>{" "}
                    <span className="lt-mono">{file.path}</span>
                    <div className={["lt-dim", "lt-environment-view-20"].filter(Boolean).join(" ")} >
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
