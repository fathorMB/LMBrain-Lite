import "./harness.css";
import { type ReactNode } from "react";
import { describeLastCall, formatAgo, formatStartTime } from "../../lib/mcpStatus";
import type { HarnessDriftEntry, McpServerEntry, McpStatus, McpToolEntry } from "../../types";
import { Icon } from "../Shared/Icon";
import { DetailDrawer, TooltipRows, useTooltip } from "../Viz";
import { hostSummary, particleKey, serverOwner, shortDigest, type ApprovalStep, type HostView } from "./model";

// ─── Live hero ───────────────────────────────────────────────────

const TONE_TEXT: Record<HostView["tone"], string> = { live: "live", idle: "idle", warn: "degraded", unknown: "not checked" };

function HostNode({ host, now, selected, onOpen }: { host: HostView; now: number; selected: boolean; onOpen: () => void }) {
  const tooltip = useTooltip(
    <TooltipRows
      title={host.label}
      rows={[
        ["State", host.state],
        ["File", host.file],
        ["Sidecars", String(host.connections.length)],
        ["Last call", host.lastTool ? `${host.lastTool}${host.lastCall != null ? ` · ${formatAgo(host.lastCall, now)}` : ""}` : "—"],
      ]}
      note={host.reason ?? undefined}
    />,
  );
  return (
    <button type="button" className={`lt-mcp-node lt-mcp-node--${host.tone}${selected ? " is-selected" : ""}`} aria-label={`${hostSummary(host, now)}. Open the details`} aria-pressed={selected} onClick={onOpen} {...tooltip}>
      <span className="lt-mcp-node-dot" aria-hidden="true" />
      <span className="lt-mcp-node-name">{host.label}</span>
      <span className="lt-mcp-node-state">{host.state}</span>
      {host.reason && <span className="lt-mcp-node-reason">{host.reason}</span>}
    </button>
  );
}

/** The link between a host and the sidecar. It pulses while a sidecar runs; each recent call sends a particle. */
function Link({ host, now, toward }: { host: HostView; now: number; toward: "right" | "left" }) {
  const particle = host.tone === "live" ? particleKey(host, now) : null;
  return (
    <div className={`lt-mcp-link lt-mcp-link--${host.tone} lt-mcp-link--${toward}`} aria-hidden="true">
      <span className="lt-mcp-link-line" />
      {particle && <span key={particle} className="lt-mcp-particle" />}
      {host.lastTool && host.tone === "live" && <span className="lt-mcp-link-label">{host.lastTool}</span>}
    </div>
  );
}

export function LiveHero({ hosts, status, now, selected, onSelect }: { hosts: [HostView, HostView]; status: McpStatus | null; now: number; selected: string | null; onSelect: (id: string) => void }) {
  const [left, right] = hosts;
  const summary = `MCP live map. ${hosts.map((host) => hostSummary(host, now)).join(". ")}.`;
  const live = hosts.some((host) => host.tone === "live");
  const center = useTooltip(
    <TooltipRows
      title="lmbrain-lite-mcp"
      rows={[
        ["Registration", status?.registration ?? "not checked"],
        ["Command", status?.command ?? "—"],
        ["Connections", String(status?.connections.length ?? 0)],
      ]}
      note={status?.problems.length ? status.problems.join(" ") : undefined}
    />,
  );
  const centerTone = !status ? "unknown" : status.registration !== "registered" ? "warn" : live ? "live" : "idle";
  return (
    <section className="lt-mcp-hero" aria-label={summary}>
      <HostNode host={left} now={now} selected={selected === left.id} onOpen={() => onSelect(left.id)} />
      <Link host={left} now={now} toward="right" />
      <button
        type="button"
        className={`lt-mcp-core lt-mcp-core--${centerTone}${selected === "sidecar" ? " is-selected" : ""}`}
        aria-label={`lmbrain-lite sidecar: ${status?.registration ?? "not checked"}, ${status?.connections.length ?? 0} connections. Open the details`}
        aria-pressed={selected === "sidecar"}
        onClick={() => onSelect("sidecar")}
        {...center}
      >
        <Icon name="logo" size={30} />
        <span className="lt-mcp-core-name">lmbrain-lite</span>
        <span className="lt-mcp-core-state">{status ? status.registration : "not checked"}</span>
      </button>
      <Link host={right} now={now} toward="left" />
      <HostNode host={right} now={now} selected={selected === right.id} onOpen={() => onSelect(right.id)} />
    </section>
  );
}

export function HostDrawer({ host, now, onClose }: { host: HostView; now: number; onClose: () => void }) {
  return (
    <DetailDrawer title={host.label} subtitle={`${TONE_TEXT[host.tone]} · ${host.state}`} ariaLabel={`${host.label} details`} onClose={onClose} className="lt-mcp-drawer">
      <dl className="lt-mcp-facts">
        <Fact term="File">
          <code>
            {host.file} → {host.key}
          </code>
        </Fact>
        <Fact term="State">{host.state}</Fact>
        {host.reason && <Fact term="Reason">{host.reason}</Fact>}
      </dl>
      <h4 className="lt-mcp-subhead">Sidecars · {host.connections.length}</h4>
      {host.connections.length === 0 ? (
        <p className="lt-dim">
          No sidecar runs for {host.label}. Start <code>{host.command}</code> in this repository.
        </p>
      ) : (
        <ul className="lt-mcp-conns">
          {host.connections.map((connection) => (
            <li key={connection.pid}>
              <div>
                <b>{connection.client_name ?? host.label}</b>
                {connection.client_version && <span className="lt-dim"> {connection.client_version}</span>}
              </div>
              <div className="lt-mono lt-dim">
                pid {connection.pid} · started {formatStartTime(connection.started)}
              </div>
              <div className="lt-mono">{describeLastCall(connection, now)}</div>
            </li>
          ))}
        </ul>
      )}
    </DetailDrawer>
  );
}

export function SidecarDrawer({ status, onClose }: { status: McpStatus | null; onClose: () => void }) {
  return (
    <DetailDrawer title="lmbrain-lite-mcp" subtitle={status?.registration ?? "not checked"} ariaLabel="Sidecar details" onClose={onClose} className="lt-mcp-drawer">
      <dl className="lt-mcp-facts">
        <Fact term="Command">
          <code>{status?.command ?? "—"}</code>
        </Fact>
        <Fact term="Resolves">{status ? (status.command_resolves ? "yes" : "no: the hosts cannot start it") : "—"}</Fact>
        <Fact term="Files">
          {status?.hosts.length
            ? status.hosts.map((host) => (
                <div key={host.host}>
                  <code>{host.file}</code> · {host.state}
                </div>
              ))
            : "—"}
        </Fact>
      </dl>
      {status && status.problems.length > 0 && (
        <>
          <h4 className="lt-mcp-subhead">Problems</h4>
          <ul className="lt-mcp-problems">
            {status.problems.map((problem) => (
              <li key={problem}>{problem}</li>
            ))}
          </ul>
        </>
      )}
      <p className="lt-dim">The app writes the registration each time the workspace opens. Each host starts its own sidecar.</p>
    </DetailDrawer>
  );
}

function Fact({ term, children }: { term: string; children: ReactNode }) {
  return (
    <div>
      <dt>{term}</dt>
      <dd>{children}</dd>
    </div>
  );
}

// ─── Tool catalog ────────────────────────────────────────────────

export function ToolCard({ tool, lastCall, now }: { tool: McpToolEntry; lastCall: number | undefined; now: number }) {
  const required = tool.parameters.filter((parameter) => parameter.required).length;
  return (
    <article className="lt-mcp-tool" aria-label={tool.name}>
      <header>
        <code className="lt-mcp-tool-name">{tool.name}</code>
        <span className={`lt-mcp-access lt-mcp-access--${tool.writes ? "writes" : "reads"}`}>{tool.writes ? "writes" : "read-only"}</span>
      </header>
      <p>{tool.description}</p>
      {lastCall !== undefined && (
        <div className="lt-mcp-tool-called">
          <span className="lt-mcp-node-dot" aria-hidden="true" /> last called {formatAgo(lastCall, now)}
        </div>
      )}
      {tool.parameters.length > 0 ? (
        <details className="lt-mcp-params">
          <summary>
            Parameters · {tool.parameters.length}
            {required > 0 && <span className="lt-dim"> ({required} required)</span>}
          </summary>
          <ul>
            {tool.parameters.map((parameter) => (
              <li key={parameter.name}>
                <code className="lt-mcp-param-name">
                  {parameter.name}
                  {parameter.required && <span aria-label="required">*</span>}
                </code>
                <code className="lt-mcp-param-kind">{parameter.kind}</code>
                {parameter.description && <span className="lt-mcp-param-desc">{parameter.description}</span>}
              </li>
            ))}
          </ul>
        </details>
      ) : (
        <div className="lt-dim lt-mcp-noparams">No parameters</div>
      )}
    </article>
  );
}

// ─── Other servers ───────────────────────────────────────────────

export function ServerCard({ server }: { server: McpServerEntry }) {
  const mine = server.written_by === "app";
  const command = [server.command || "no command", ...server.args].join(" ");
  return (
    <article className={`lt-mcp-server${mine ? " lt-mcp-server--app" : ""}`} aria-label={`${server.name} in ${server.file}, ${serverOwner(server)}`}>
      <header>
        <b>{server.name}</b>
        <span className={`lt-chip${mine ? " lt-mcp-owner--app" : ""}`}>{serverOwner(server)}</span>
      </header>
      {mine && server.purpose && <div className="lt-mcp-server-purpose">{server.purpose}</div>}
      <code className="lt-mcp-server-cmd" title={command}>
        {command}
      </code>
      <div className="lt-dim lt-mono lt-mcp-server-file">{server.file}</div>
    </article>
  );
}

// ─── Harness manifest ────────────────────────────────────────────

const STEP_ICON: Record<ApprovalStep["state"], string> = { done: "check", current: "pending", todo: "remove", warn: "warning" };

export function ApprovalStepper({ steps }: { steps: ApprovalStep[] }) {
  const position = steps.filter((step) => step.state === "done").length;
  return (
    <ol className="lt-mcp-steps" aria-label={`Harness manifest: ${position} of ${steps.length} steps done. ${steps.map((step) => `${step.label}: ${step.state}`).join(", ")}`}>
      {steps.map((step) => (
        <li key={step.id} className={`lt-mcp-step lt-mcp-step--${step.state}`} aria-current={step.state === "current" ? "step" : undefined}>
          <span className="lt-mcp-step-mark" aria-hidden="true">
            <Icon name={STEP_ICON[step.state]} size={13} />
          </span>
          <span className="lt-mcp-step-label">{step.label}</span>
          <span className="lt-mcp-step-detail">{step.detail}</span>
        </li>
      ))}
    </ol>
  );
}

export function DriftList({ drift }: { drift: HarnessDriftEntry[] }) {
  return (
    <ul className="lt-mcp-drift" aria-label={`${drift.length} drifted ${drift.length === 1 ? "file" : "files"}`}>
      {drift.map((entry) => (
        <li key={entry.path} className={`lt-mcp-drift-row lt-mcp-drift-row--${entry.state}`}>
          <span className="lt-mcp-drift-sign" aria-hidden="true">
            {entry.state === "missing" ? "−" : "~"}
          </span>
          <code className="lt-mcp-drift-path">{entry.path}</code>
          <span className="lt-mcp-drift-state">{entry.state}</span>
          <span className="lt-mcp-drift-digest lt-mono">
            <del>{shortDigest(entry.expected_digest)}</del>
            <span aria-hidden="true"> → </span>
            <ins>{entry.actual_digest ? shortDigest(entry.actual_digest) : "missing"}</ins>
          </span>
        </li>
      ))}
    </ul>
  );
}
