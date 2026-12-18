import type { SceneEntry, SceneRun, ScenesData } from "../../types";

export type SceneFilter = "all" | "launchable" | "captured" | "no-command";

export function matchesFilter(scene: SceneEntry, filter: string): boolean {
  switch (filter) {
    case "launchable":
      return scene.command !== null;
    case "no-command":
      return scene.command === null;
    case "captured":
      return scene.captures.length > 0;
    default:
      return true;
  }
}

export function matchesQuery(scene: SceneEntry, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return [scene.name, scene.purpose, scene.command ?? "", ...scene.milestones, ...scene.shots.map((shot) => shot.id)].some((text) => text.toLowerCase().includes(needle));
}

/** The last part of a scene path without its extension: `Assets/Scenes/TestLot.unity` → `TestLot`. */
export function shortName(name: string): string {
  const last = name.replace(/\\/g, "/").split("/").pop() ?? name;
  return last.replace(/\.(unity|tscn|scn|tres)$/i, "") || name;
}

/** The newest run of the scene that the app started. */
export function latestRun(runs: SceneRun[], scene: string): SceneRun | null {
  return runs.filter((run) => run.scene === scene).sort((left, right) => right.id - left.id)[0] ?? null;
}

export function runningRuns(runs: SceneRun[]): SceneRun[] {
  return runs.filter((run) => run.running);
}

export type RunState = "running" | "finished" | "failed";

export function runState(run: SceneRun): RunState {
  if (run.running) return "running";
  return run.exit_code === 0 ? "finished" : "failed";
}

export const RUN_LABEL: Record<RunState, string> = { running: "running", finished: "finished", failed: "failed" };
export const RUN_PILL: Record<RunState, string> = { running: "approved", finished: "done", failed: "crit" };

export function runSummary(run: SceneRun): string {
  if (run.running) return `running · process ${run.pid}`;
  return run.exit_code === null ? "stopped" : `exit code ${run.exit_code}`;
}

/** The marked scene is not a row of `scenes.md` now. */
export function markerIsStale(data: ScenesData): boolean {
  return data.marker !== null && !data.scenes.some((scene) => scene.name === data.marker?.scene);
}

export function countBy(scenes: SceneEntry[]): Record<SceneFilter, number> {
  return {
    all: scenes.length,
    launchable: scenes.filter((scene) => scene.command !== null).length,
    captured: scenes.filter((scene) => scene.captures.length > 0).length,
    "no-command": scenes.filter((scene) => scene.command === null).length,
  };
}

/** The scenes in file order, with the state-of-the-art scene first. */
export function orderScenes(scenes: SceneEntry[]): SceneEntry[] {
  return [...scenes].sort((left, right) => Number(right.state_of_the_art) - Number(left.state_of_the_art));
}
