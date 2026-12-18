import "./ScenesView.css";
import { useCallback, useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getSceneRuns, getScenes, launchScene, stopSceneRun } from "../../lib/commands";
import type { SceneRun, ScenesData } from "../../types";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile, Skeleton } from "../Viz";
import { MarkerBanner, SceneCard, SceneDrawer, ScenesEmpty, SecondInstanceDialog } from "./ScenesParts";
import { countBy, latestRun, markerIsStale, matchesFilter, matchesQuery, orderScenes, runningRuns } from "./model";

/** How often the page reads the output of a running scene. */
const POLL_MS = 1000;

function message(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

/** Scenes (#82): the test scenes and labs of `scenes.md`, with a launch button and the state-of-the-art marker. */
export function ScenesView() {
  const { state, showToast, navigateTo } = useWorkspace();
  const gamedev = state.currentWorkspace?.profile === "gamedev";
  const [data, setData] = useState<ScenesData | null>(null);
  const [runs, setRuns] = useState<SceneRun[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [filter, setFilter] = useState(CHIP_ALL);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState<string | null>(null);
  const [tab, setTab] = useState("captures");
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState<{ scene: string; warnings: string[] } | null>(null);

  useEffect(() => {
    if (!gamedev) return;
    let alive = true;
    Promise.all([getScenes(), getSceneRuns().catch(() => [] as SceneRun[])])
      .then(([scenes, current]) => {
        if (!alive) return;
        setData(scenes);
        setRuns(current);
        setError(null);
      })
      .catch((reason: unknown) => {
        if (alive) setError(message(reason));
      });
    return () => {
      alive = false;
    };
  }, [gamedev]);

  const running = runningRuns(runs).length > 0;
  useEffect(() => {
    if (!running) return;
    const timer = window.setInterval(() => {
      getSceneRuns()
        .then(setRuns)
        .catch(() => {});
    }, POLL_MS);
    return () => window.clearInterval(timer);
  }, [running]);

  const refreshRuns = useCallback(async () => {
    try {
      setRuns(await getSceneRuns());
    } catch {
      // The next poll tries again.
    }
  }, []);

  if (!gamedev) return null;

  const launch = async (scene: string, confirmed: boolean) => {
    setBusy(true);
    try {
      const result = await launchScene(scene, confirmed);
      if (!result.run) {
        setConfirm({ scene, warnings: result.warnings });
        return;
      }
      setConfirm(null);
      setSelected(scene);
      setTab("output");
      await refreshRuns();
      showToast(`Started the launch command of ${scene}.`);
    } catch (reason) {
      showToast(message(reason));
    } finally {
      setBusy(false);
    }
  };

  const stop = async (id: number) => {
    try {
      await stopSceneRun(id);
      await refreshRuns();
    } catch (reason) {
      showToast(message(reason));
    }
  };

  const scenes = data ? orderScenes(data.scenes) : [];
  const shown = scenes.filter((scene) => matchesFilter(scene, filter) && matchesQuery(scene, query));
  const counts = countBy(scenes);
  const scene = scenes.find((item) => item.name === selected) ?? null;
  const openScene = (name: string) => {
    setSelected((current) => (current === name ? null : name));
    setTab("captures");
  };

  return (
    <div className="lt-scenes">
      <div className="lt-scenes-main">
        <header className="lt-scenes-head">
          <Icon name="scenes" size={14} />
          <span>
            The test scenes and labs of <code>.lmbrain-lite/scenes.md</code>. Launch runs only the command of the row of that scene, in the project folder.
          </span>
        </header>

        {error ? (
          <div className="lt-critbox" role="alert">
            {error}
          </div>
        ) : data === null ? (
          <Skeleton variant="block" height={320} label="Loading the scenes" />
        ) : data.scenes.length === 0 ? (
          <>
            <MarkerBanner marker={data.marker} stale={markerIsStale(data)} />
            <ScenesEmpty fileFound={data.file_found} />
          </>
        ) : (
          <>
            <MarkerBanner marker={data.marker} stale={markerIsStale(data)} />
            <div className="lt-scenes-kpis">
              <KpiTile label="Scenes" value={counts.all} hint={`${counts["no-command"]} without a command`} />
              <KpiTile label="Launchable" value={counts.launchable} color="var(--good)" hint="a command in scenes.md" />
              <KpiTile label="With captures" value={counts.captured} color="var(--violet)" hint="from look reviews" />
              <KpiTile label="Running now" value={runningRuns(runs).length} color="var(--warn)" now={running} hint="started from the app" />
            </div>

            <div className="lt-scenes-filters">
              <label className="lt-scenes-search">
                <Icon name="search" size={13} />
                <input type="search" value={query} placeholder="Search scenes, purposes, shots…" aria-label="Search the scenes" onChange={(event) => setQuery(event.target.value)} />
              </label>
              <ChipFilter
                label="Show"
                value={filter}
                onChange={setFilter}
                allLabel="All"
                allCount={counts.all}
                options={[
                  { value: "launchable", count: counts.launchable },
                  { value: "captured", label: "with captures", count: counts.captured },
                  { value: "no-command", label: "no command", count: counts["no-command"] },
                ]}
              />
            </div>

            {shown.length === 0 ? (
              <EmptyState compact title="No scenes match" hint="Clear the chip or change the search." />
            ) : (
              <div className="lt-scenes-grid lt-stagger" aria-label={`${shown.length} scenes`}>
                {shown.map((item) => (
                  <SceneCard
                    key={item.name}
                    scene={item}
                    run={latestRun(runs, item.name)}
                    selected={item.name === selected}
                    busy={busy}
                    onOpen={() => openScene(item.name)}
                    onLaunch={() => void launch(item.name, false)}
                    onOpenReview={() => navigateTo("visual-review")}
                  />
                ))}
              </div>
            )}
          </>
        )}
      </div>
      {scene && (
        <SceneDrawer
          key={scene.name}
          scene={scene}
          run={latestRun(runs, scene.name)}
          tab={tab}
          onTab={setTab}
          onClose={() => setSelected(null)}
          onStop={(id) => void stop(id)}
          onOpenReview={() => navigateTo("visual-review")}
        />
      )}
      {confirm && <SecondInstanceDialog scene={confirm.scene} warnings={confirm.warnings} onCancel={() => setConfirm(null)} onConfirm={() => void launch(confirm.scene, true)} />}
    </div>
  );
}
