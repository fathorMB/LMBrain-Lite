// A link from another page (Pulse) can ask the Roadmap to open at a task.
// The page takes the request when it renders the roadmap.

export interface RoadmapTarget {
  milestone: string;
  task: string | null;
}

let target: RoadmapTarget | null = null;

/** Asks the Roadmap to open `milestone` and show `task`. Call it before the navigation. */
export function setRoadmapTarget(milestone: string, task: string | null = null): void {
  target = { milestone, task };
}

/** The pending request, if there is one. The call removes it. */
export function takeRoadmapTarget(): RoadmapTarget | null {
  const value = target;
  target = null;
  return value;
}
