import type { MemoryEncounter, MemoryRelationship, ProjectMemory } from "../../types";
import { parseLogTime } from "../../lib/logTime";
import { seriesColor } from "../Viz";

/** The days after which a record that was not seen starts to fade, and the days at which it is faintest. */
export const FADE_START_DAYS = 30;
export const FADE_FULL_DAYS = 180;
/** The faintest a card gets. It stays readable. */
export const FADE_MIN = 0.5;

export const RELATIONSHIPS: MemoryRelationship[] = ["dependency", "consumer", "integration", "upstream", "sibling", "tooling", "reference", "other"];

/** A fixed colour for each relationship, from the series palette. */
export function relationshipColor(relationship: string): string {
  const index = RELATIONSHIPS.indexOf(relationship as MemoryRelationship);
  return seriesColor(index < 0 ? RELATIONSHIPS.length - 1 : index);
}

/** A memory time: RFC 3339 with an offset, or the local log format. */
export function memoryTime(value: string | null | undefined): Date | null {
  if (!value) return null;
  const parsed = Date.parse(value);
  if (!Number.isNaN(parsed) && /[zZ]|[+-]\d{2}:?\d{2}$/.test(value)) return new Date(parsed);
  return parseLogTime(value);
}

export function daysSince(value: string | null | undefined, now: Date = new Date()): number | null {
  const at = memoryTime(value);
  return at ? Math.max(0, Math.floor((now.getTime() - at.getTime()) / 86_400_000)) : null;
}

/** `today`, `yesterday`, `3 days ago`, `5 weeks ago`, `4 months ago`, or `unknown`. */
export function seenAgo(value: string | null | undefined, now: Date = new Date()): string {
  const days = daysSince(value, now);
  if (days === null) return "unknown";
  if (days === 0) return "today";
  if (days === 1) return "yesterday";
  if (days < 14) return `${days} days ago`;
  if (days < 60) return `${Math.round(days / 7)} weeks ago`;
  return `${Math.round(days / 30)} months ago`;
}

/** The opacity of a card: 1 until FADE_START_DAYS without a visit, then down to FADE_MIN at FADE_FULL_DAYS. */
export function staleness(lastSeen: string | null | undefined, now: Date = new Date()): number {
  const days = daysSince(lastSeen, now);
  if (days === null || days <= FADE_START_DAYS) return 1;
  const share = Math.min(1, (days - FADE_START_DAYS) / (FADE_FULL_DAYS - FADE_START_DAYS));
  return 1 - share * (1 - FADE_MIN);
}

/** `github.com` from a remote URL (`https://…`, `git@host:…`, or a bare `host/owner/repo`). */
export function remoteHost(remote: string | null | undefined): string | null {
  if (!remote) return null;
  const ssh = /^[\w.-]+@([^:]+):/.exec(remote);
  if (ssh) return ssh[1]!;
  try {
    return new URL(remote).host || null;
  } catch {
    return remote.split("/")[0] || null;
  }
}

export interface StripDot {
  encounter: MemoryEncounter;
  /** The place on the strip, from 0 (first encounter) to 1 (now). */
  x: number;
}

/**
 * The encounters on a time line from the first one (0) to now (1). With one
 * encounter the dot is at 0: the line then shows the time since that visit.
 */
export function encounterStrip(encounters: MemoryEncounter[], now: Date = new Date()): StripDot[] {
  const timed = encounters
    .map((encounter) => ({ encounter, at: memoryTime(encounter.timestamp)?.getTime() ?? null }))
    .filter((item): item is { encounter: MemoryEncounter; at: number } => item.at !== null)
    .sort((a, b) => a.at - b.at);
  const first = timed[0]?.at;
  if (first === undefined) return [];
  const span = Math.max(now.getTime() - first, 1);
  return timed.map((item) => ({ encounter: item.encounter, x: Math.min(1, Math.max(0, (item.at - first) / span)) }));
}

export function describeStrip(memory: ProjectMemory, now: Date = new Date()): string {
  const count = memory.encounter_count || memory.encounters.length;
  return `${count} ${count === 1 ? "encounter" : "encounters"}, last seen ${seenAgo(memory.last_seen, now)}`;
}

export interface MemoryFilter {
  status: string;
  relationship: string;
  tags: string[];
  query: string;
}

export function matchesFilter(memory: ProjectMemory, filter: MemoryFilter): boolean {
  if (filter.status !== "all" && memory.status !== filter.status) return false;
  if (filter.relationship !== "all" && memory.relationship !== filter.relationship) return false;
  if (filter.tags.length > 0 && !filter.tags.some((tag) => memory.tags.includes(tag))) return false;
  const needle = filter.query.trim().toLowerCase();
  if (!needle) return true;
  const text = `${memory.id} ${memory.name} ${memory.summary} ${memory.relevance} ${memory.tags.join(" ")} ${memory.remote_url ?? ""} ${memory.repository_path}`.toLowerCase();
  return text.includes(needle);
}

/** How many records have each value, for the chip counts. */
export function countBy(values: string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const value of values) counts.set(value, (counts.get(value) ?? 0) + 1);
  return counts;
}
