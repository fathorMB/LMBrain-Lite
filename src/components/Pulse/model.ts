import type { ActivityBucket, Diagnostic, LogEntry, Milestone, MilestoneSummary, TaskRef } from "../../types";
import { localDay, parseLogTime } from "../../lib/logTime";
import { actorRole } from "../Viz/palette";

/** The number of days of the activity sparkline in the header. */
export const ACTIVITY_DAYS = 14;

/** The log lines of each of the last `days` days, oldest first; the last item is today. Days without lines are 0. */
export function activityDays(buckets: ActivityBucket[], days: number = ACTIVITY_DAYS, today: Date = new Date()): number[] {
  const totals = new Map(buckets.map((bucket) => [bucket.day, bucket.total]));
  return Array.from({ length: days }, (_, index) => {
    const day = new Date(today.getFullYear(), today.getMonth(), today.getDate() - (days - 1 - index));
    return totals.get(localDay(day)) ?? 0;
  });
}

/** True when the log line is about the milestone `id` or one of its tasks. */
function touches(entry: LogEntry, id: string): boolean {
  return entry.target === id || (entry.target?.startsWith(`${id}/`) ?? false);
}

export interface MilestoneTimes {
  /** When the milestone became active; the creation date when the log does not say. */
  started: string | null;
  /** The newest log line about the milestone or its tasks. */
  lastChange: string | null;
}

/** `log` is newest first, as the backend gives it. */
export function milestoneTimes(milestone: Milestone, log: LogEntry[]): MilestoneTimes {
  const own = log.filter((entry) => touches(entry, milestone.id));
  const activation = own.find((entry) => entry.kind === "status" && /->\s*active\b/.test(entry.message));
  return {
    started: activation?.timestamp ?? (milestone.created || own[own.length - 1]?.timestamp || null),
    lastChange: own[0]?.timestamp ?? null,
  };
}

/** The newest `blocked` line of a task: when it was blocked. `null` when the log does not say. */
export function blockedSince(task: TaskRef, log: LogEntry[]): string | null {
  const target = `${task.milestone_id}/${task.task_id}`;
  return log.find((entry) => entry.target === target && entry.kind === "task" && /^blocked\b/i.test(entry.message))?.timestamp ?? null;
}

/** The approved milestones in priority order: the queue after the active one. */
export function upNext(milestones: MilestoneSummary[], limit = 4): MilestoneSummary[] {
  return milestones
    .filter((milestone) => milestone.status === "approved")
    .sort((a, b) => a.priority - b.priority || a.id.localeCompare(b.id))
    .slice(0, limit);
}

/** The proposed milestone that comes first: the one the operator approves next. */
export function firstProposed(milestones: MilestoneSummary[]): MilestoneSummary | null {
  return [...milestones].filter((milestone) => milestone.status === "proposed").sort((a, b) => a.priority - b.priority || a.id.localeCompare(b.id))[0] ?? null;
}

export type Severity = Diagnostic["severity"];
export const SEVERITIES: Severity[] = ["error", "warning", "info"];

export function diagnosticCounts(diagnostics: Diagnostic[]): Record<Severity, number> {
  const counts: Record<Severity, number> = { error: 0, warning: 0, info: 0 };
  for (const diagnostic of diagnostics) counts[diagnostic.severity] += 1;
  return counts;
}

/** The icon of a log kind. Unknown kinds get a neutral dot. */
export function kindIcon(kind: string): string {
  switch (kind) {
    case "task":
      return "check_circle";
    case "decision":
      return "switch";
    case "commit":
      return "branch";
    case "test":
      return "shield";
    case "release":
      return "up";
    case "status":
      return "right";
    case "milestone":
      return "roadmap";
    case "note":
      return "article";
    default:
      return "pending";
  }
}

/** The letter of the avatar: `L` for the lead, `S` for a sub-agent, `O` for the operator. */
export function actorInitial(actor: string): string {
  const by = actorRole(actor);
  if (by === "lead") return "L";
  if (by === "sub" || by.startsWith("sub:")) return "S";
  if (by === "operator") return "O";
  return (by.trim()[0] ?? "?").toUpperCase();
}

/** A stable key for a log line, to find the lines that the watcher just added. */
export function entryKey(entry: LogEntry): string {
  return `${entry.timestamp}|${entry.by}|${entry.target ?? "-"}|${entry.kind}|${entry.message}`;
}

/** The age of a timestamp in whole days, for the sort of the alert band. */
export function ageDays(timestamp: string | null, now: Date = new Date()): number | null {
  const at = timestamp ? parseLogTime(timestamp) : null;
  return at ? Math.floor((now.getTime() - at.getTime()) / 86_400_000) : null;
}
