import { useEffect, useState } from "react";
import { getInsights, getProjectLog } from "../../lib/commands";
import type { LogEntry, MilestoneLeadTime } from "../../types";

/** Enough lines for the task history of every milestone. */
const LOG_DEPTH = 5000;

export interface RoadmapHistory {
  /** The log, newest first. Empty while it loads. */
  log: LogEntry[];
  /** The lead time of each done milestone, by id. */
  leadTimes: Map<string, MilestoneLeadTime>;
}

/** The time data of the Roadmap. `revision` changes when the roadmap changes, and the data is read again. */
export function useRoadmapHistory(revision: unknown): RoadmapHistory {
  const [history, setHistory] = useState<RoadmapHistory>({ log: [], leadTimes: new Map() });
  useEffect(() => {
    let alive = true;
    void Promise.all([getProjectLog(LOG_DEPTH).catch(() => [] as LogEntry[]), getInsights().catch(() => null)]).then(([log, insights]) => {
      if (!alive) return;
      setHistory({ log: log ?? [], leadTimes: new Map((insights?.lead_time.milestones ?? []).map((item) => [item.id, item])) });
    });
    return () => {
      alive = false;
    };
  }, [revision]);
  return history;
}
