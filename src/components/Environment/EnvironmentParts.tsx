import { type ReactNode } from "react";
import type { CodeIndexStatus, HarnessConfigurationPlan, HarnessDriftEntry, HarnessStatus } from "../../types";
import { CodeIndexCard } from "../CodeIndex/CodeIndexCard";
import { ApprovalStepper, DriftList } from "../Mcp/McpParts";
import { approvalSteps } from "../Mcp/model";
import { Icon } from "../Shared/Icon";
import { DetailDrawer, EmptyState, KpiTile, ProgressRing, TooltipRows, useTooltip } from "../Viz";
import type { HarnessApprovalStatus } from "../../types";
import { FILE_ACTION, TONE_COLOR, TONE_VALUE, ago, formatBytes, freshness, freshnessColor, type ToolTile } from "./model";

const HOST_LABELS: Record<string, string> = { "claude-code": "Claude Code", codex: "Codex" };

// ─── Toolchain board ─────────────────────────────────────────────

export function ToolTileCard({ tile, selected, onOpen }: { tile: ToolTile; selected: boolean; onOpen: () => void }) {
  const tooltip = useTooltip(<TooltipRows title={tile.name} rows={[["State", tile.state], ["Version", tile.version ?? "—"]]} note={tile.fix ?? undefined} />);
  return (
    <button
      type="button"
      className={`lt-env-tile lt-env-tile--${tile.tone}${selected ? " is-selected" : ""}`}
      aria-label={`${tile.name}: ${tile.state}${tile.version ? `, version ${tile.version}` : ""}. Open the details`}
      aria-pressed={selected}
      onClick={onOpen}
      {...tooltip}
    >
      <ProgressRing value={TONE_VALUE[tile.tone]} color={TONE_COLOR[tile.tone]} size={46} thickness={5} ariaLabel={`${tile.name} ${tile.state}`}>
        <Icon name={tile.tone === "ready" ? "check" : tile.tone === "degraded" ? "warning" : tile.tone === "busy" ? "refresh" : "remove"} size={14} />
      </ProgressRing>
      <span className="lt-env-tile-text">
        <span className="lt-env-tile-name">{tile.name}</span>
        <span className="lt-env-tile-state">{tile.state}</span>
        <span className="lt-env-tile-version lt-mono">{tile.version ?? "—"}</span>
      </span>
    </button>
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

function Fix({ tile }: { tile: ToolTile }) {
  if (!tile.fix) return null;
  return (
    <div className="lt-env-fix">
      <Icon name="right" size={13} />
      <span>{tile.fix}</span>
    </div>
  );
}

export function ToolDrawer({
  tile,
  host,
  gitVersion,
  approval,
  onClose,
  onOpenHarnesses,
}: {
  tile: ToolTile;
  host: HarnessStatus | null;
  gitVersion: string | null | undefined;
  approval: HarnessApprovalStatus | null;
  onClose: () => void;
  onOpenHarnesses: () => void;
}) {
  let body: ReactNode;
  if (tile.id === "tokensave") {
    body = <CodeIndexCard />;
  } else if (tile.id === "claude" || tile.id === "codex") {
    body = (
      <>
        <dl className="lt-env-facts">
          <Fact term="State">{tile.state}</Fact>
          <Fact term="Version">{host?.version ?? "—"}</Fact>
          <Fact term="Executable">
            <code>{host?.executable ?? "—"}</code>
          </Fact>
          {host?.detail && <Fact term="Detail">{host.detail}</Fact>}
          <Fact term="Checked">{ago(host?.probed_at ?? null) ?? "—"}</Fact>
        </dl>
        <Fix tile={tile} />
        {host && (
          <dl className="lt-env-facts">
            <Fact term="Install">
              <code>{host.install_command}</code>
            </Fact>
            <Fact term="Guide">
              <a href={host.install_url} target="_blank" rel="noopener noreferrer">
                {host.install_url}
              </a>
            </Fact>
          </dl>
        )}
        <p className="lt-dim">The app does not start or install the hosts. You start the lead in your own terminal.</p>
        <button type="button" className="lt-btn" onClick={onOpenHarnesses}>
          Open Settings → Harnesses <Icon name="right" size={13} />
        </button>
      </>
    );
  } else if (tile.id === "git") {
    body = (
      <>
        <dl className="lt-env-facts">
          <Fact term="State">{tile.state}</Fact>
          <Fact term="Version">{gitVersion ?? "—"}</Fact>
        </dl>
        <Fix tile={tile} />
        <p className="lt-dim">The Repository page, the worktrees and the code analysis use the git on PATH.</p>
      </>
    );
  } else {
    body = (
      <>
        <dl className="lt-env-facts">
          <Fact term="State">{approval?.state ?? "—"}</Fact>
          <Fact term="Digest">
            <code>{approval?.manifest_digest ?? "—"}</code>
          </Fact>
          <Fact term="Approved">
            <code>{approval?.approved_digest ?? "—"}</code>
          </Fact>
          <Fact term="By">{approval?.approved_by ? `${approval.approved_by}${approval.approved_at ? ` · ${approval.approved_at.slice(0, 10)}` : ""}` : "—"}</Fact>
        </dl>
        <Fix tile={tile} />
        <p className="lt-dim">
          The page is read-only. The lead manages <code>.lmbrain-lite/HARNESSES.json</code> with the <code>harness_*</code> tools: validate, set, preview, approve, apply, revoke.
        </p>
      </>
    );
  }
  return (
    <DetailDrawer title={tile.name} subtitle={tile.state} ariaLabel={`${tile.name} details`} onClose={onClose} className="lt-env-drawer">
      {body}
    </DetailDrawer>
  );
}

// ─── Code index ──────────────────────────────────────────────────

export function CodeIndexPanel({ status, busy, onSync, onSetup }: { status: CodeIndexStatus | null; busy: boolean; onSync: () => void; onSetup: () => void }) {
  if (!status) return <EmptyState compact title="Reading the Code Index status…" />;
  const running = status.state === "indexing" || status.state === "syncing";
  const fresh = freshness(status);
  const setup = status.state === "binary-missing" || status.state === "binary-outdated" || status.state === "disabled";
  return (
    <div className={`lt-env-index${running ? " is-running" : ""}`}>
      <div className="lt-env-gauge">
        {fresh ? (
          <ProgressRing value={fresh.score} color={freshnessColor(fresh)} size={124} thickness={10} ariaLabel={`Index freshness: ${fresh.label}. Indexed ${ago(fresh.indexedAt) ?? "at an unknown time"}, the last change in the tree ${ago(status.index.tree_modified) ?? "unknown"}.`}>
            <span className="lt-env-gauge-value">{fresh.score >= 1 ? "Fresh" : fresh.label.replace(" behind", "")}</span>
            <span className="lt-env-gauge-sub">{fresh.score >= 1 ? "up to date" : "behind"}</span>
          </ProgressRing>
        ) : (
          <ProgressRing value={0} size={124} thickness={10} ariaLabel="No index yet">
            <span className="lt-env-gauge-sub">no index</span>
          </ProgressRing>
        )}
        <dl className="lt-env-times">
          <div>
            <dt>Indexed</dt>
            <dd>{ago(fresh?.indexedAt ?? null) ?? "never"}</dd>
          </div>
          <div>
            <dt>Tree changed</dt>
            <dd>{ago(status.index.tree_modified) ?? "—"}</dd>
          </div>
        </dl>
      </div>
      <div className="lt-env-index-main">
        {status.index.present ? (
          <div className="lt-env-index-kpis">
            <KpiTile label="Symbols" value={status.index.nodes ?? 0} hint="nodes in the graph" />
            <KpiTile label="Relations" value={status.index.edges ?? 0} color="var(--violet)" hint="edges: calls, uses, contains" />
            <KpiTile label="Files" value={status.index.files ?? 0} color="var(--good)" hint={formatBytes(status.index.db_bytes) ?? "no database"} />
          </div>
        ) : (
          <EmptyState compact title="No index yet" hint={setup ? "Set up tokensave first. Then the app builds the index." : "Select Sync now. The app builds the index with tokensave."} />
        )}
        {running && (
          <div className="lt-env-progress" role="status" aria-label={`${status.state === "indexing" ? "Indexing" : "Syncing"}, started ${ago(status.job_started) ?? "now"}`}>
            <span className="lt-env-progress-bar" aria-hidden="true" />
            <span>
              {status.state === "indexing" ? "Indexing" : "Syncing"}… started {ago(status.job_started) ?? "now"}
            </span>
          </div>
        )}
        {status.state === "failed" && status.last_error && (
          <div className="lt-critbox" role="alert">
            {status.last_error.split("\n")[0]}
          </div>
        )}
        <div className="lt-env-index-actions">
          {setup ? (
            <>
              <span className="lt-env-fix">
                <Icon name="right" size={13} />
                {status.state === "disabled" ? "The Code Index is off for this workspace." : status.state === "binary-outdated" ? `tokensave ${status.binary.version ?? ""} is older than ${status.binary.min_version}.` : "tokensave is not installed on this machine."}
              </span>
              <button type="button" className="lt-btn lt-btn--primary" onClick={onSetup}>
                {status.state === "disabled" ? "Open the Code Index" : "Show the setup"}
              </button>
            </>
          ) : (
            <>
              <button type="button" className="lt-btn lt-btn--primary" disabled={busy || running} onClick={onSync}>
                <Icon name="refresh" size={13} /> Sync now
              </button>
              <button type="button" className="lt-btn lt-btn--ghost" onClick={onSetup}>
                More…
              </button>
              <span className="lt-dim lt-mono">
                tokensave {status.binary.version ?? ""} · {status.index.default_branch ?? "no branch"} · {status.index.tracked_branches} {status.index.tracked_branches === 1 ? "branch" : "branches"}
              </span>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

// ─── Harness manifest ────────────────────────────────────────────

export function HarnessPanel({ approval, plan, drift }: { approval: HarnessApprovalStatus | null; plan: HarnessConfigurationPlan | null; drift: HarnessDriftEntry[] }) {
  if (!approval) return <EmptyState compact title="Reading the harness manifest…" />;
  const steps = approvalSteps(approval, drift);
  if (approval.state === "unconfigured") {
    return (
      <>
        <ApprovalStepper steps={steps} />
        <EmptyState
          compact
          illustration={<Icon name="environment" size={22} />}
          title="No harness manifest"
          hint={
            <>
              This project has not opted into governed harness configuration. Ask the lead to declare <code>.lmbrain-lite/HARNESSES.json</code> with <code>harness_config_validate</code> and <code>harness_config_set</code>.
            </>
          }
        />
      </>
    );
  }
  const drifted = new Set(drift.map((entry) => entry.path));
  return (
    <>
      <ApprovalStepper steps={steps} />
      {plan?.has_conflicts && (
        <div className="lt-critbox" role="alert">
          The native configuration has conflicts. The lead must resolve them before the approval or the apply.
        </div>
      )}
      {drift.length > 0 && <DriftList drift={drift} />}
      <div className="lt-env-hosts">
        {(plan?.hosts ?? []).map((host) => (
          <section key={host.host} className={`lt-env-host${host.ready ? "" : " lt-env-host--warn"}`} aria-label={`${HOST_LABELS[host.host] ?? host.host}: ${host.ready ? "ready" : "needs attention"}, ${host.native_files.length} planned files`}>
            <header>
              <b>{HOST_LABELS[host.host] ?? host.host}</b>
              <span className={`lt-env-badge lt-env-badge--${host.ready ? "create" : "conflict"}`}>{host.ready ? "ready" : "needs attention"}</span>
            </header>
            <div className="lt-env-host-caps">
              {host.tools.map((tool) => (
                <span key={tool.tool} className={`lt-chip lt-mono${tool.available ? "" : " lt-env-missing"}`} title={tool.resolved_path ?? "not found"}>
                  {tool.available ? "✓" : "✕"} {tool.tool}
                </span>
              ))}
              {host.lsp && <span className="lt-chip">LSP {host.lsp.state}</span>}
              {host.browser_mcp && <span className="lt-chip" title={host.browser_mcp.detail}>browser {host.browser_mcp.state}</span>}
            </div>
            {host.native_files.length === 0 ? (
              <p className="lt-dim">No native file for this host.</p>
            ) : (
              <ul className="lt-env-files" aria-label={`Planned files for ${HOST_LABELS[host.host] ?? host.host}`}>
                {host.native_files.map((file) => {
                  const action = FILE_ACTION[file.action];
                  return (
                    <li key={file.path} className={drifted.has(file.path) ? "is-drifted" : undefined}>
                      <span className={`lt-env-badge lt-env-badge--${action.tone}`}>{action.label}</span>
                      <code>{file.path}</code>
                      {drifted.has(file.path) && <span className="lt-env-badge lt-env-badge--conflict">drift</span>}
                      <span className="lt-env-file-detail">{file.detail}</span>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        ))}
      </div>
    </>
  );
}
