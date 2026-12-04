import "./McpView.css";
import { useEffect, useState } from "react";
import { useMcpStatus } from "../../hooks/useMcpStatus";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getHarnessApprovalStatus, getHarnessDrift, getMcpOtherServers, getMcpManualSetup, getMcpToolCatalog, planHarnessConfiguration } from "../../lib/commands";
import type { HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry, McpServerEntry, McpToolEntry } from "../../types";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile, Skeleton } from "../Viz";
import { ApprovalStepper, DriftList, HostDrawer, LiveHero, ServerCard, SidecarDrawer, ToolCard } from "./McpParts";
import { approvalSteps, categoryCounts, hostView, lastCalls, matchesTool } from "./model";

interface Harness {
  plan: HarnessConfigurationPlan | null;
  approval: HarnessApprovalStatus | null;
  drift: HarnessDriftEntry[];
}

/** MCP (#47): a live map of the hosts and the sidecar, the tool catalog, the other servers and the harness manifest. */
export function McpView() {
  const { navigateTo, state } = useWorkspace();
  const workspacePath = state.currentWorkspace?.path;
  const { status, now } = useMcpStatus();
  const [harness, setHarness] = useState<Harness>({ plan: null, approval: null, drift: [] });
  // The tools come from the registry of the sidecar (#34): the same names
  // and the same text that the agent sees in `tools/list`.
  const [tools, setTools] = useState<McpToolEntry[] | null>(null);
  const [servers, setServers] = useState<McpServerEntry[] | null>(null);
  const [manualResult, setManualResult] = useState<{ path: string | undefined; text: string } | null>(null);
  const manual = manualResult && manualResult.path === workspacePath ? manualResult.text : null;
  const [copyState, setCopyState] = useState("");
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState(CHIP_ALL);
  const [selected, setSelected] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    Promise.all([planHarnessConfiguration().catch(() => null), getHarnessApprovalStatus().catch(() => null), getHarnessDrift().catch(() => [])]).then(([plan, approval, drift]) => {
      if (!cancelled) setHarness({ plan, approval, drift: drift ?? [] });
    });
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
    getMcpManualSetup().then((text) => { if (!cancelled) setManualResult({ path: workspacePath, text }); }).catch(() => { if (!cancelled) setManualResult(null); });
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
  }, [status, workspacePath]);

  const copyManual = async () => {
    if (!manual) return;
    try {
      await navigator.clipboard.writeText(manual);
      setCopyState("Copied");
    } catch {
      setCopyState("Copy failed");
    }
  };

  const hosts = [hostView("claude-code", status, harness.plan), hostView("codex", status, harness.plan)] as [ReturnType<typeof hostView>, ReturnType<typeof hostView>];
  const calls = lastCalls(status);
  const catalog = tools ?? [];
  const categories = categoryCounts(catalog);
  const shown = catalog.filter((tool) => matchesTool(tool, query) && (category === CHIP_ALL || tool.category === category));
  const groups = categories.map(([name]) => [name, shown.filter((tool) => tool.category === name)] as const).filter(([, list]) => list.length > 0);
  const steps = approvalSteps(harness.approval, harness.drift);
  const selectedHost = hosts.find((host) => host.id === selected) ?? null;
  const mine = (servers ?? []).filter((server) => server.written_by === "app").length;

  return (
    <div className="lt-mcp">
      <div className="lt-mcp-main">
        <LiveHero hosts={hosts} status={status} now={now} selected={selected} onSelect={(id) => setSelected((current) => (current === id ? null : id))} />
        {status && !status.command_resolves && (
          <div className="lt-critbox" role="alert">
            The command <code>{status.command}</code> does not resolve to an executable. The hosts cannot start the sidecar.
          </div>
        )}

        <div className="lt-mcp-kpis">
          <KpiTile label="Tools" value={catalog.length} hint={`${catalog.filter((tool) => tool.writes).length} write, ${catalog.filter((tool) => !tool.writes).length} read-only`} />
          <KpiTile label="Live sidecars" value={status?.connections.length ?? 0} color="var(--good)" now={(status?.connections.length ?? 0) > 0} hint={hosts.filter((host) => host.connections.length > 0).map((host) => host.label).join(", ") || "no host connected"} />
          <KpiTile label="Other servers" value={servers?.length ?? 0} color="var(--violet)" hint={`${mine} written by LMBrain`} />
          <KpiTile label="Drifted files" value={harness.drift.length} color={harness.drift.length > 0 ? "var(--warn)" : "var(--good)"} hint="against the approved manifest" />
        </div>

        <section className="lt-mcp-section" aria-labelledby="lt-mcp-manual">
          <header className="lt-mcp-section-head"><h2 id="lt-mcp-manual">Manual setup</h2></header>
          <p>Copy these TOML tables into a compatible host configuration, then restart the host. For a user-level file, update the paths when switching workspaces.</p>
          {manual ? <><pre className="lt-mcp-manual-code">{manual}</pre><button type="button" className="lt-btn" onClick={() => void copyManual()}>Copy TOML</button><span role="status">{copyState}</span></> : <p>Manual setup is not available yet.</p>}
        </section>
        <section className="lt-mcp-section" aria-labelledby="lt-mcp-tools">
          <header className="lt-mcp-section-head">
            <h2 id="lt-mcp-tools">Tools the agent sees</h2>
            <span className="lt-dim">The text of the sidecar registry, the same as in tools/list.</span>
          </header>
          {tools === null ? (
            <Skeleton variant="block" height={120} label="Loading the tools" />
          ) : catalog.length === 0 ? (
            <EmptyState compact illustration={<Icon name="mcp" size={24} />} title="The tool list of the sidecar is not available" hint="Open the workspace again. The app reads the registry that it bundles." />
          ) : (
            <>
              <div className="lt-mcp-filters">
                <label className="lt-mcp-search">
                  <Icon name="search" size={13} />
                  <input type="search" value={query} placeholder="Search tools and parameters…" aria-label="Search the tools" onChange={(event) => setQuery(event.target.value)} />
                </label>
                <ChipFilter label="Category" value={category} onChange={setCategory} allLabel="All" allCount={catalog.length} options={categories.map(([value, count]) => ({ value, count }))} />
              </div>
              {groups.length === 0 ? (
                <EmptyState compact title="No tool matches" hint="Change the search or the category." />
              ) : (
                groups.map(([name, list]) => (
                  <div key={name} className="lt-mcp-group">
                    <h3>
                      {name} <span>{list.length}</span>
                    </h3>
                    <div className="lt-mcp-tools lt-stagger">
                      {list.map((tool) => (
                        <ToolCard key={tool.name} tool={tool} lastCall={calls.get(tool.name)} now={now} />
                      ))}
                    </div>
                  </div>
                ))
              )}
            </>
          )}
        </section>

        <div className="lt-mcp-split">
          <section className="lt-mcp-section" aria-labelledby="lt-mcp-servers">
            <header className="lt-mcp-section-head">
              <h2 id="lt-mcp-servers">Other MCP servers</h2>
              <span className="lt-dim">From .mcp.json and .codex/config.toml. The app does not start them.</span>
            </header>
            {servers === null ? (
              <Skeleton lines={3} label="Loading the servers" />
            ) : servers.length === 0 ? (
              <EmptyState compact title="No other MCP server" hint="Servers that you add to .mcp.json or .codex/config.toml show here." />
            ) : (
              <div className="lt-mcp-servers lt-stagger">
                {servers.map((server) => (
                  <ServerCard key={`${server.file}:${server.name}`} server={server} />
                ))}
              </div>
            )}
          </section>

          <section className="lt-mcp-section" aria-labelledby="lt-mcp-harness">
            <header className="lt-mcp-section-head">
              <h2 id="lt-mcp-harness">Harness manifest</h2>
              <span className="lt-dim">HARNESSES.json is inert until you approve its exact digest on this machine.</span>
            </header>
            <ApprovalStepper steps={steps} />
            {harness.drift.length > 0 && <DriftList drift={harness.drift} />}
            <div>
              <button type="button" className="lt-btn" onClick={() => navigateTo("environment")}>
                Open Environment <Icon name="right" size={13} />
              </button>
            </div>
          </section>
        </div>
      </div>
      {selected === "sidecar" && <SidecarDrawer status={status} onClose={() => setSelected(null)} />}
      {selectedHost && <HostDrawer key={selectedHost.id} host={selectedHost} now={now} onClose={() => setSelected(null)} />}
    </div>
  );
}
