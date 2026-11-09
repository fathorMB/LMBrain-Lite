import { Fragment, useEffect, useMemo, useState } from "react";
import { useMcpStatus } from "../../hooks/useMcpStatus";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getHarnessApprovalStatus, getHarnessDrift, getMcpOtherServers, getMcpToolCatalog, planHarnessConfiguration } from "../../lib/commands";
import { connectionHostLabel, describeLastCall, formatStartTime, groupToolsByCategory } from "../../lib/mcpStatus";
import type { HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry, McpServerEntry, McpToolEntry } from "../../types";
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
  const { status: mcpStatus, now: mcpNow } = useMcpStatus();
  const [plan, setPlan] = useState<HarnessConfigurationPlan | null>(null);
  const [approval, setApproval] = useState<HarnessApprovalStatus | null>(null);
  const [drift, setDrift] = useState<HarnessDriftEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  // The tools come from the registry of the sidecar (#34): the same names
  // and the same text that the agent sees in `tools/list`.
  const [tools, setTools] = useState<McpToolEntry[] | null>(null);
  const [servers, setServers] = useState<McpServerEntry[]>([]);
  const toolGroups = useMemo(() => groupToolsByCategory(tools ?? []), [tools]);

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

  useEffect(() => {
    let cancelled = false;
    getMcpToolCatalog()
      .then((catalog) => {
        if (!cancelled) setTools(catalog ?? []);
      })
      .catch(() => {
        if (!cancelled) setTools([]);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  // The registration files change when the app registers the servers
  // again, thus the list is read again with each new MCP status.
  useEffect(() => {
    let cancelled = false;
    getMcpOtherServers()
      .then((list) => {
        if (!cancelled) setServers(list ?? []);
      })
      .catch(() => {
        if (!cancelled) setServers([]);
      });
    return () => {
      cancelled = true;
    };
  }, [mcpStatus]);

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
                // The file on disk, compared with what the app wrote at open (#32).
                const file = mcpStatus?.hosts.find((registered) => registered.host === name) ?? null;
                const problem = file && file.state !== "written" ? file : null;
                return (
                  <div className="lt-item" key={host.host}>
                    <span className="lt-chip">
                      <span className={`lt-dot${problem || ready === false ? " lt-dot--warn" : file === null && ready === null ? " lt-dot--idle" : ""}`} />
                    </span>
                    <div className="lt-item-grow">
                      <div className="lt-item-t">{HOST_LABELS[host.host] ?? host.host}</div>
                      <div className="lt-item-s lt-mono">{HOST_FILES[host.host] ?? ""}</div>
                      {problem?.detail && (
                        <div className="lt-item-s" style={{ color: "var(--warn)" }}>
                          {problem.detail}
                        </div>
                      )}
                    </div>
                    <span className="lt-dim lt-mono" style={{ fontSize: 11.5 }}>
                      {problem ? problem.state : ready === false ? "prerequisites missing" : ready ? "ready" : "written on open"}
                    </span>
                  </div>
                );
              })}
            </div>
            {mcpStatus && !mcpStatus.command_resolves && (
              <div className="lt-critbox" role="alert" style={{ marginTop: 10 }}>
                The command <code>{mcpStatus.command}</code> does not resolve to an executable.
              </div>
            )}
            {error && (
              <div className="lt-critbox" role="alert" style={{ marginTop: 10 }}>
                {error}
              </div>
            )}
          </Card>
          <Card>
            <Eyebrow>Live connections</Eyebrow>
            <p className="lt-muted" style={{ fontSize: 12.5, margin: "0 0 8px" }}>
              Each agent host starts its own sidecar. The list follows the hosts that run now.
            </p>
            {mcpStatus && mcpStatus.connections.length > 0 ? (
              <div className="lt-list">
                {mcpStatus.connections.map((connection) => (
                  <div className="lt-item" key={connection.pid}>
                    <span className="lt-chip">
                      <span className="lt-dot" />
                    </span>
                    <div className="lt-item-grow">
                      <div className="lt-item-t">
                        {connectionHostLabel(connection)}
                        {connection.client_version && <span className="lt-dim"> {connection.client_version}</span>}
                      </div>
                      <div className="lt-item-s lt-mono">
                        pid {connection.pid} · started {formatStartTime(connection.started)}
                      </div>
                    </div>
                    <span className="lt-dim lt-mono" style={{ fontSize: 11.5 }}>
                      {describeLastCall(connection, mcpNow)}
                    </span>
                  </div>
                ))}
              </div>
            ) : (
              <Empty>
                No agent host is connected. Start <code>claude</code> or <code>codex</code> in this repository.
              </Empty>
            )}
          </Card>
          <Card className="lt-tw">
            <Eyebrow>Tools the agent sees{tools && tools.length > 0 ? ` · ${tools.length}` : ""}</Eyebrow>
            {tools && tools.length === 0 ? (
              <Empty>The tool list of the sidecar is not available.</Empty>
            ) : (
              <table className="lt-table">
                <thead>
                  <tr>
                    <th>Tool</th>
                    <th>Does</th>
                  </tr>
                </thead>
                <tbody>
                  {toolGroups.map((group) => (
                    <Fragment key={group.category}>
                      <tr className="lt-table-group">
                        <td colSpan={2}>
                          {group.category} · {group.tools.length}
                        </td>
                      </tr>
                      {group.tools.map((tool) => (
                        <tr key={tool.name}>
                          <td className="lt-id">{tool.name}</td>
                          <td>
                            <span className="lt-clamp" title={tool.description}>
                              {tool.description}
                            </span>
                          </td>
                        </tr>
                      ))}
                    </Fragment>
                  ))}
                </tbody>
              </table>
            )}
          </Card>
          <Card>
            <Eyebrow>Other MCP servers in this workspace</Eyebrow>
            <p className="lt-muted" style={{ fontSize: 12.5, margin: "0 0 8px" }}>
              Read from <code>.mcp.json</code> and <code>.codex/config.toml</code>. The app does not start these servers, thus it shows no tools for them.
            </p>
            {servers.length > 0 ? (
              <div className="lt-list">
                {servers.map((server) => (
                  <div className="lt-item" key={`${server.file}:${server.name}`}>
                    <div className="lt-item-grow" style={{ minWidth: 0 }}>
                      <div className="lt-item-t">
                        {server.name}
                        <span className="lt-dim"> · {HOST_LABELS[server.host] ?? server.host}</span>
                      </div>
                      <div className="lt-item-s lt-mono" style={{ overflowWrap: "anywhere" }} title={server.file}>
                        {[server.command || "no command", ...server.args].join(" ")}
                      </div>
                    </div>
                    <Pill kind={server.written_by === "app" ? "approved" : "neutral"}>
                      {server.written_by === "app" ? `app · ${server.purpose ?? "written by the app"}` : "operator"}
                    </Pill>
                  </div>
                ))}
              </div>
            ) : (
              <Empty>No other MCP server is registered.</Empty>
            )}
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
