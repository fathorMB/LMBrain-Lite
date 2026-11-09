import "./EnvironmentView.css";
import { useCallback, useEffect, useState } from "react";
import { codeIndexSync, getGitVersion, getHarnessApprovalStatus, getHarnessDrift, planHarnessConfiguration, probeHarnesses } from "../../lib/commands";
import type { HarnessApprovalStatus, HarnessConfigurationPlan, HarnessDriftEntry, HarnessStatus } from "../../types";
import { useWorkspace } from "../../hooks/useWorkspace";
import { useCodeIndexStatus } from "../CodeIndex/useCodeIndex";
import { RefreshButton } from "../RefreshButton";
import { CodeIndexPanel, HarnessPanel, ToolDrawer, ToolTileCard } from "./EnvironmentParts";
import { gitTile, harnessTile, hostTile, tokensaveTile, type ToolId } from "./model";

interface Harness {
  approval: HarnessApprovalStatus | null;
  plan: HarnessConfigurationPlan | null;
  drift: HarnessDriftEntry[];
  error: string | null;
}

interface Loaded {
  hosts: HarnessStatus[];
  gitVersion: string | null;
  harness: Harness;
}

function message(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

async function loadEnvironment(): Promise<Loaded> {
  const [hosts, gitVersion, harness] = await Promise.all([
    probeHarnesses().catch(() => [] as HarnessStatus[]),
    getGitVersion().catch(() => null),
    (async (): Promise<Harness> => {
      try {
        const approval = await getHarnessApprovalStatus();
        if (approval.state === "unconfigured") return { approval, plan: null, drift: [], error: null };
        const [plan, drift] = await Promise.all([planHarnessConfiguration(), getHarnessDrift()]);
        return { approval, plan, drift, error: null };
      } catch (reason) {
        return { approval: null, plan: null, drift: [], error: message(reason) };
      }
    })(),
  ]);
  return { hosts: hosts ?? [], gitVersion: gitVersion ?? null, harness };
}

/** Environment (#49): the toolchain of the workspace, the Code Index and the harness manifest. Read-only for the manifest. */
export function EnvironmentView() {
  const { navigateTo } = useWorkspace();
  const { status: index, error: indexError, refresh: refreshIndex } = useCodeIndexStatus();
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  const [loading, setLoading] = useState(true);
  const [selected, setSelected] = useState<ToolId | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [syncError, setSyncError] = useState<string | null>(null);

  const apply = useCallback((result: Loaded) => {
    setLoaded(result);
    setLoading(false);
  }, []);

  useEffect(() => {
    let alive = true;
    void loadEnvironment().then((result) => {
      if (alive) apply(result);
    });
    return () => {
      alive = false;
    };
  }, [apply]);

  const refresh = () => {
    setLoading(true);
    void Promise.all([loadEnvironment().then(apply), refreshIndex()]);
  };

  const sync = async () => {
    setSyncing(true);
    setSyncError(null);
    try {
      await codeIndexSync();
      await refreshIndex();
    } catch (reason) {
      setSyncError(message(reason));
    } finally {
      setSyncing(false);
    }
  };

  const host = (id: "claude" | "codex") => loaded?.hosts.find((candidate) => candidate.host === id) ?? null;
  const harness = loaded?.harness ?? { approval: null, plan: null, drift: [], error: null };
  const tiles = [
    hostTile("claude", host("claude")),
    hostTile("codex", host("codex")),
    tokensaveTile(index),
    gitTile(loaded ? loaded.gitVersion : undefined),
    harnessTile(harness.approval, harness.drift, harness.plan?.has_conflicts ?? false),
  ];
  const ready = tiles.filter((tile) => tile.tone === "ready" || tile.tone === "busy").length;
  const selectedTile = tiles.find((tile) => tile.id === selected) ?? null;

  return (
    <div className="lt-env">
      <div className="lt-env-main">
        <header className="lt-env-head">
          <span className="lt-dim">The tools this workspace depends on. The app does not install them: each tile says what makes it ready.</span>
          <RefreshButton loading={loading} onClick={refresh} />
        </header>

        <section className="lt-env-section" aria-labelledby="lt-env-toolchain">
          <header className="lt-env-section-head">
            <h2 id="lt-env-toolchain">Toolchain</h2>
            <span className="lt-dim">
              {ready} of {tiles.length} ready
            </span>
          </header>
          <div className="lt-env-board lt-stagger">
            {tiles.map((tile) => (
              <ToolTileCard key={tile.id} tile={tile} selected={selected === tile.id} onOpen={() => setSelected((current) => (current === tile.id ? null : tile.id))} />
            ))}
          </div>
        </section>

        <section className="lt-env-section" aria-labelledby="lt-env-index">
          <header className="lt-env-section-head">
            <h2 id="lt-env-index">Code Index</h2>
            <span className="lt-dim">The agents navigate the code through a local tokensave index.</span>
          </header>
          {(indexError || syncError) && (
            <div className="lt-critbox" role="alert">
              {syncError ?? indexError}
            </div>
          )}
          <CodeIndexPanel status={index} busy={syncing} onSync={() => void sync()} onSetup={() => setSelected("tokensave")} />
        </section>

        <section className="lt-env-section" aria-labelledby="lt-env-harness">
          <header className="lt-env-section-head">
            <h2 id="lt-env-harness">Harness manifest</h2>
            <span className="lt-dim">Read-only here. The lead manages it with the harness_* MCP tools.</span>
          </header>
          {harness.error && (
            <div className="lt-critbox" role="alert">
              {harness.error}
            </div>
          )}
          {loaded && !harness.error && <HarnessPanel approval={harness.approval} plan={harness.plan} drift={harness.drift} />}
        </section>
      </div>
      {selectedTile && (
        <ToolDrawer
          key={selectedTile.id}
          tile={selectedTile}
          host={selectedTile.id === "claude" || selectedTile.id === "codex" ? host(selectedTile.id) : null}
          gitVersion={loaded?.gitVersion}
          approval={harness.approval}
          onClose={() => setSelected(null)}
          onOpenHarnesses={() => navigateTo("harnesses")}
        />
      )}
    </div>
  );
}
