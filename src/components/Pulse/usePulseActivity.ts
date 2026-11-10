import { useEffect, useState } from "react";
import { getInsights, getProjectLog } from "../../lib/commands";
import type { LogEntry } from "../../types";
import { activityDays } from "./model";

/** Enough lines to find when the active milestone started and when a task was blocked. */
const LOG_DEPTH = 2000;

export interface PulseActivity {
  /** The log lines per day of the last 14 days, oldest first. `null` while it loads or when Insights fails. */
  days: number[] | null;
  /** The log, newest first, deeper than the digest's recent log. */
  log: LogEntry[];
}

/**
 * The data of Pulse that is not in the digest. `revision` changes when the
 * digest changes (the watcher reported a change), and the data is read again.
 */
export function usePulseActivity(revision: string): PulseActivity {
  const [activity, setActivity] = useState<PulseActivity>({ days: null, log: [] });

  useEffect(() => {
    let alive = true;
    void Promise.all([getInsights().catch(() => null), getProjectLog(LOG_DEPTH).catch(() => [] as LogEntry[])]).then(([insights, log]) => {
      if (!alive) return;
      setActivity({ days: insights ? activityDays(insights.activity.buckets) : null, log: log ?? [] });
    });
    return () => {
      alive = false;
    };
  }, [revision]);

  return activity;
}
