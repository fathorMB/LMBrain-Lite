import type { LogEntry, Milestone, Task, TaskState } from "../../types";
import { parseLogTime } from "../../lib/logTime";

/** The order of the journey lane: where the project was, is and goes. */
export const JOURNEY_ORDER = ["done", "active", "review", "waiting", "approved", "proposed", "dropped"] as const;
export const ROADMAP_STATUSES = JOURNEY_ORDER;

/** The milestones for the journey lane: done on the left, then active, approved, proposed, dropped; priority inside a status. */
export function journeyOrder(milestones: Milestone[]): Milestone[] {
  const rank = (status: string) => {
    const index = (JOURNEY_ORDER as readonly string[]).indexOf(status);
    return index < 0 ? JOURNEY_ORDER.length : index;
  };
  return [...milestones].sort((a, b) => rank(a.status) - rank(b.status) || a.priority - b.priority || a.id.localeCompare(b.id));
}

export function statusCounts(milestones: Milestone[]): Record<string, number> {
  const counts: Record<string, number> = {};
  for (const milestone of milestones) counts[milestone.status] = (counts[milestone.status] ?? 0) + 1;
  return counts;
}

/** The log `task` lines of one milestone, oldest first. */
function taskEvents(milestone: Milestone, log: LogEntry[]): LogEntry[] {
  const prefix = `${milestone.id}/`;
  return log.filter((entry) => entry.kind === "task" && entry.target?.startsWith(prefix)).reverse();
}

/** The state that a `task` log line sets, or `added` for a new task. `null`: the line does not say. */
export function taskEventState(message: string): TaskState | "added" | null {
  const text = message.trim().toLowerCase();
  if (text.startsWith("added")) return "added";
  if (text.startsWith("done")) return "done";
  if (text.startsWith("blocked")) return "blocked";
  if (text.startsWith("dropped")) return "dropped";
  if (text.startsWith("open")) return "open";
  return null;
}

/** When each task last changed state, from the log. `log` is newest first. */
export function taskChanges(milestone: Milestone, log: LogEntry[]): Map<string, string> {
  const changes = new Map<string, string>();
  for (const entry of taskEvents(milestone, log)) {
    const task = entry.target!.slice(milestone.id.length + 1);
    if (taskEventState(entry.message) !== null) changes.set(task, entry.timestamp);
  }
  return changes;
}

export interface BurnPoint {
  at: string;
  /** The tasks that are not done at this time. */
  open: number;
}

/**
 * The tasks still to do over time, replayed from the log: the creation line
 * gives the first tasks. `added` adds one. `done` and `dropped` remove it.
 * `open` and `blocked` add it back. The last point is the current state, so a log
 * with gaps still ends on the true value. `log` is newest first.
 */
export function burnDown(milestone: Milestone, log: LogEntry[]): BurnPoint[] {
  const own = log.filter((entry) => entry.target === milestone.id).reverse();
  const creation = own.find((entry) => entry.kind === "milestone" && entry.message.startsWith("created"));
  const events = taskEvents(milestone, log);
  const added = events.filter((entry) => taskEventState(entry.message) === "added").length;
  const created = /with (\d+) tasks?/.exec(creation?.message ?? "");
  let known = created ? Number(created[1]) : Math.max(milestone.tasks.length - added, 0);
  const closed = new Set<string>();
  const start = creation?.timestamp || milestone.created || events[0]?.timestamp;
  const points: BurnPoint[] = start ? [{ at: start, open: known }] : [];

  for (const entry of events) {
    const task = entry.target!.slice(milestone.id.length + 1);
    const state = taskEventState(entry.message);
    if (state === "added") known += 1;
    else if (state === "done" || state === "dropped") closed.add(task);
    else if (state === "open" || state === "blocked") closed.delete(task);
    else continue;
    points.push({ at: entry.timestamp, open: Math.max(known - closed.size, 0) });
  }

  const current = milestone.total - milestone.done;
  const last = points[points.length - 1];
  if (!last || last.open !== current) points.push({ at: milestone.updated || last?.at || "", open: current });
  return points;
}

/** Group tasks by state. Show the dropped group when it has tasks. */
export function taskFlow(tasks: Task[]): Array<{ state: TaskState; tasks: Task[] }> {
  const states: TaskState[] = ["blocked", "open", "done", "dropped"];
  return states.map((state) => ({ state, tasks: tasks.filter((task) => task.state === state) }))
    .filter((group) => group.state !== "dropped" || group.tasks.length > 0);
}

/** `ids` with the milestone `id` moved to `index`. */
export function moveId(ids: string[], id: string, index: number): string[] {
  const rest = ids.filter((value) => value !== id);
  const at = Math.min(Math.max(index, 0), rest.length);
  return [...rest.slice(0, at), id, ...rest.slice(at)];
}

/** `Sep 4` from a date or a log timestamp; the raw value when it does not parse. */
export function shortDate(value: string): string {
  const at = parseLogTime(value);
  return at ? at.toLocaleDateString("en-US", { month: "short", day: "numeric" }) : value;
}
