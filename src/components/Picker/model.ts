import type { KitHealth, LogEntry, WorkspaceCard, WorkspaceSummary } from "../../types";
import type { Segment } from "../Viz";
import { statusColor } from "../Viz";

/** The log timestamps are local and minute-precision: `2026-09-04T11:52`. */
export function parseLogTime(value: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::(\d{2}))?)?/.exec(value.trim());
  if (!match) return null;
  const [, y, mo, d, h = "0", mi = "0", s = "0"] = match;
  const date = new Date(Number(y), Number(mo) - 1, Number(d), Number(h), Number(mi), Number(s));
  return Number.isNaN(date.getTime()) ? null : date;
}

/** `just now`, `12 min ago`, `2 h ago`, `yesterday`, `5 d ago`, or the date. */
export function relativeTime(value: string, now: Date = new Date()): string {
  const at = parseLogTime(value);
  if (!at) return value;
  const minutes = Math.floor((now.getTime() - at.getTime()) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  if (days === 1) return "yesterday";
  if (days < 30) return `${days} d ago`;
  return value.slice(0, 10);
}

/** The health of the card: the live card is better than the copy in the recent list. */
export function cardHealth(summary: WorkspaceSummary, card: WorkspaceCard | undefined): KitHealth {
  if (!card) return summary.health;
  if (!card.exists || !card.has_kit) return "none";
  return card.diagnostics.length > 0 ? "warn" : "ok";
}

export function healthLabel(health: KitHealth, card: WorkspaceCard | undefined): string {
  if (card && !card.exists) return "Folder not found";
  if (health === "none") return "No kit";
  if (health === "warn") {
    const count = card?.diagnostics.length ?? 0;
    return count > 0 ? `${count} ${count === 1 ? "diagnostic" : "diagnostics"}` : "Needs attention";
  }
  return "Kit healthy";
}

/** The done / open / blocked parts of the active milestone, for a `ProgressRing`. */
export function milestoneSegments(card: WorkspaceCard | undefined): Segment[] {
  const milestone = card?.active_milestone;
  if (!milestone) return [];
  const open = Math.max(milestone.total - milestone.done - milestone.blocked, 0);
  return [
    { label: "done", value: milestone.done, color: statusColor("done") },
    { label: "open", value: open, color: statusColor("active") },
    { label: "blocked", value: milestone.blocked, color: statusColor("blocked") },
  ];
}

/** `lead · 2 h ago`, from the newest log line. */
export function lastActivity(card: WorkspaceCard | undefined, now?: Date): { by: string; when: string } | null {
  const entry: LogEntry | undefined = card?.recent_log[0];
  if (!entry) return null;
  return { by: entry.by, when: relativeTime(entry.timestamp, now) };
}

export function activityTotal(card: WorkspaceCard | undefined): number {
  return card?.activity.reduce((all, day) => all + day, 0) ?? 0;
}

/** The text of the sparkline for assistive technology. */
export function describeActivity(card: WorkspaceCard | undefined): string {
  const days = card?.activity.length ?? 0;
  const total = activityTotal(card);
  const today = card?.activity[days - 1] ?? 0;
  return `${total} log ${total === 1 ? "line" : "lines"} in the last ${days} days, ${today} today`;
}

/**
 * The index of the card after a key press in a grid of `count` cards with
 * `columns` columns. `null`: the key does not move the focus.
 */
export function nextCardIndex(key: string, index: number, count: number, columns: number): number | null {
  if (count === 0) return null;
  const cols = Math.max(1, columns);
  const clamp = (value: number) => Math.min(Math.max(value, 0), count - 1);
  switch (key) {
    case "ArrowRight":
      return clamp(index + 1);
    case "ArrowLeft":
      return clamp(index - 1);
    case "ArrowDown":
      return clamp(index + cols);
    case "ArrowUp":
      return clamp(index - cols);
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}
