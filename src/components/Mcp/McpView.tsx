import { useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getHarnessApprovalStatus, getHarnessDrift, planHarnessConfiguration } from "../../lib/commands";
import { LMBRAIN_MCP_TOOLS } from "../../lib/mcpCatalog";
import type { HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry } from "../../types";
import { Card, Empty, Eyebrow, Pill } from "../Shared/Card";

// The app registers the server for both hosts on every open (#31), also
// when HARNESSES.json declares only one of them.
const REGISTERED_HOSTS = ["claude-code", "codex"] as const;
const HOST_LABELS: Record<string, string> = { "claude-code": "Claude Code", codex: "Codex" };
const HOST_FILES: Record<string, string> = {
  "claude-code": ".mcp.json → mcpServers.lmbrain-lite",
  codex: ".codex/config.toml → mcp_servers.lmbrain-lite",
};

export function McpView() {
  const { navigateTo } = useWorkspace();
  const [plan, setPlan] = useState<HarnessConfigurationPlan | null>(null);
  const [approval, setApproval] = useState<HarnessApprovalStatus | null>(null);
  const [drift, setDrift] = useState<HarnessDriftEntry[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    Promise.all([planHarnessConfiguration().catch(() => null), getHarnessApprovalStatus().catch(() => null), getHarnessDrift().catch(() => [])])
      .then(([p, a, d]) => {
        if (cancelled) return;
        setPlan(p);
        setApproval(a);
        setDrift(d);
      })
      .catch((err) => {
        if (!cancelled) setError(String(err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const approvalKind = approval?.state === "approved" ? "approved" : approval?.state === "stale" ? "warn" : approval?.state === "approval-required" ? "proposed" : "neutral";

  return (
    <div style={{ height: "100%", overflow: "auto", padding: "24px 26px 40px" }}>
      <div className="lt-grid lt-g21">
        <div className="lt-stack">
          <Card>
            <Eyebrow>Registration · lmbrain-lite-mcp</Eyebrow>
            <p className="lt-muted" style={{ fontSize: 12.5, margin: "0 0 8px" }}>
              Written into the repository every time the workspace opens. Agents get the <code>lite_*</code> tools without any setup.
            </p>
            <div className="lt-list">
              {REGISTERED_HOSTS.map((name) => {
                const host = { host: name };
                const ready = plan?.hosts.find((planned) => planned.host === name)?.ready ?? null;
                return (
                  <div className="lt-item" key={host.host}>
                    <span className="lt-chip">
                      <span className={`lt-dot${ready === false ? " lt-dot--warn" : ready === null ? " lt-dot--idle" : ""}`} />
                    </span>
                    <div className="lt-item-grow">
                      <div className="lt-item-t">{HOST_LABELS[host.host] ?? host.host}</div>
                      <div className="lt-item-s lt-mono">{HOST_FILES[host.host] ?? ""}</div>
                    </div>
                    <span className="lt-dim lt-mono" style={{ fontSize: 11.5 }}>
                      {ready === null ? "written on open" : ready ? "ready" : "prerequisites missing"}
                    </span>
                  </div>
                );
              })}
            </div>
            {error && (
              <div className="lt-critbox" role="alert" style={{ marginTop: 10 }}>
                {error}
              </div>
            )}
          </Card>
          <Card className="lt-tw">
            <Eyebrow>Tools the agent sees</Eyebrow>
            <table className="lt-table">
              <thead>
                <tr>
                  <th>Tool</th>
                  <th>Does</th>
                </tr>
              </thead>
              <tbody>
                {LMBRAIN_MCP_TOOLS.map((tool) => (
                  <tr key={tool.name}>
                    <td className="lt-id">{tool.name}</td>
                    <td>
                      {tool.description}
                      {tool.category !== "Lite" && (
                        <span className="lt-dim" style={{ marginLeft: 8, fontSize: 11 }}>
                          {tool.category}
                        </span>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Card>
        </div>
        <div className="lt-stack">
          <Card>
            <Eyebrow>Harness manifest</Eyebrow>
            <h3>HARNESSES.json</h3>
            <p className="lt-muted" style={{ fontSize: 13 }}>
              Declares what each host needs. Inert until the exact digest is approved on this machine.
            </p>
            {approval ? (
              <dl className="lt-kv">
                <dt>State</dt>
                <dd>
                  <Pill kind={approvalKind}>{approval.state}</Pill>
                </dd>
                <dt>Digest</dt>
                <dd>{approval.manifest_digest ? `${approval.manifest_digest.slice(0, 12)}…` : "—"}</dd>
                <dt>Approved by</dt>
                <dd>{approval.approved_by ? `${approval.approved_by}${approval.approved_at ? ` · ${approval.approved_at.slice(0, 10)}` : ""}` : "—"}</dd>
                <dt>Drift</dt>
                <dd style={{ color: drift.length ? "var(--warn)" : "var(--good)" }}>{drift.length ? `${drift.length} file(s)` : "none"}</dd>
              </dl>
            ) : (
              <Empty>No manifest state yet.</Empty>
            )}
            <div style={{ marginTop: 14, display: "flex", gap: 6 }}>
              <button type="button" className="lt-btn" onClick={() => navigateTo("environment")}>
                Open Environment
              </button>
            </div>
          </Card>
          {drift.length > 0 && (
            <Card>
              <Eyebrow>Drift</Eyebrow>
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
            </Card>
          )}
        </div>
      </div>
    </div>
  );
}
