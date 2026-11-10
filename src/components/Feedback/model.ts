import type { KitFeedbackNote, KitFeedbackNoteStatus, KitFeedbackReport, KitFeedbackResolution } from "../../types";

/** The severities, most serious first. `critical` comes from older notes. */
export const SEVERITIES = ["blocking", "critical", "high", "medium", "low", "info"] as const;
export const CATEGORIES = ["bug", "usability", "workflow", "documentation", "compatibility", "performance", "improvement"] as const;

const SEVERITY_COLOR: Record<string, string> = {
  blocking: "var(--crit)",
  critical: "var(--crit)",
  high: "var(--pink)",
  medium: "var(--warn)",
  low: "var(--cyan)",
  info: "var(--dim)",
};

export function severityColor(severity: string): string {
  return SEVERITY_COLOR[severity] ?? "var(--dim)";
}

export function severityRank(severity: string): number {
  const index = (SEVERITIES as readonly string[]).indexOf(severity);
  return index < 0 ? SEVERITIES.length : index;
}

export function isSerious(severity: string): boolean {
  return severity === "blocking" || severity === "critical" || severity === "high";
}

/** `3.1.10` after `3.1.9`. */
export function compareVersions(a: string, b: string): number {
  return a.localeCompare(b, undefined, { numeric: true, sensitivity: "base" });
}

export type NoteState = "open" | "resolved";

export function statusOf(note: KitFeedbackNote, statuses: KitFeedbackNoteStatus[]): KitFeedbackNoteStatus | null {
  return statuses.find((status) => status.note_id === note.id) ?? null;
}

export function stateOf(note: KitFeedbackNote, statuses: KitFeedbackNoteStatus[]): NoteState {
  return statusOf(note, statuses)?.status === "resolved" ? "resolved" : "open";
}

/** The resolution event that closed the note, if any. */
export function resolutionOf(note: KitFeedbackNote, resolutions: KitFeedbackResolution[]): KitFeedbackResolution | null {
  return [...resolutions].reverse().find((event) => event.note_id === note.id && event.kind === "resolved") ?? null;
}

export interface MatrixCell {
  severity: string;
  category: string;
  count: number;
}

/** The severities and categories that have notes, in their fixed order, and the count of each pair. */
export function matrix(notes: KitFeedbackNote[]): { severities: string[]; categories: string[]; cells: MatrixCell[]; max: number } {
  const order = (values: string[], known: readonly string[]) =>
    [...new Set(values)].sort((a, b) => {
      const ia = known.indexOf(a);
      const ib = known.indexOf(b);
      return (ia < 0 ? known.length : ia) - (ib < 0 ? known.length : ib) || a.localeCompare(b);
    });
  const severities = order(notes.map((note) => note.severity), SEVERITIES);
  const categories = order(notes.map((note) => note.category), CATEGORIES);
  const cells: MatrixCell[] = [];
  for (const severity of severities) {
    for (const category of categories) {
      cells.push({ severity, category, count: notes.filter((note) => note.severity === severity && note.category === category).length });
    }
  }
  return { severities, categories, cells, max: Math.max(1, ...cells.map((cell) => cell.count)) };
}

export interface VersionPoint {
  version: string;
  /** Notes found in this version that are still open. */
  open: number;
  /** Notes found in this version that a later release resolved. */
  resolved: number;
  /** Notes that this version resolved. */
  fixed: number;
}

/** Notes per LMBrain version, oldest version first: what each release brought and what it fixed. */
export function versionTimeline(report: KitFeedbackReport): VersionPoint[] {
  const versions = new Set(report.notes.map((note) => note.lmbrain_version).filter(Boolean));
  for (const status of report.note_statuses) if (status.resolved_in) versions.add(status.resolved_in);
  return [...versions].sort(compareVersions).map((version) => {
    const found = report.notes.filter((note) => note.lmbrain_version === version);
    const resolved = found.filter((note) => stateOf(note, report.note_statuses) === "resolved").length;
    return {
      version,
      open: found.length - resolved,
      resolved,
      fixed: report.note_statuses.filter((status) => status.status === "resolved" && status.resolved_in === version).length,
    };
  });
}

export interface FeedbackFilter {
  severities: string[];
  categories: string[];
  versions: string[];
  state: string;
  query: string;
}

export function matchesFilter(note: KitFeedbackNote, statuses: KitFeedbackNoteStatus[], filter: FeedbackFilter): boolean {
  if (filter.severities.length > 0 && !filter.severities.includes(note.severity)) return false;
  if (filter.categories.length > 0 && !filter.categories.includes(note.category)) return false;
  if (filter.versions.length > 0 && !filter.versions.includes(note.lmbrain_version)) return false;
  if (filter.state !== "all" && stateOf(note, statuses) !== filter.state) return false;
  const needle = filter.query.trim().toLowerCase();
  if (!needle) return true;
  return [note.id, note.summary, note.observed_behavior, note.expected_behavior, note.impact, note.evidence, note.workaround, note.suggested_improvement, note.actor]
    .filter(Boolean)
    .join(" ")
    .toLowerCase()
    .includes(needle);
}

/** Open notes first, then by severity, then the newest first. */
export function sortNotes(notes: KitFeedbackNote[], statuses: KitFeedbackNoteStatus[]): KitFeedbackNote[] {
  return [...notes].sort(
    (a, b) =>
      Number(stateOf(a, statuses) === "resolved") - Number(stateOf(b, statuses) === "resolved") ||
      severityRank(a.severity) - severityRank(b.severity) ||
      b.timestamp.localeCompare(a.timestamp),
  );
}

export function countBy(values: string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const value of values) counts.set(value, (counts.get(value) ?? 0) + 1);
  return counts;
}

// ─── Export (unchanged format) ───────────────────────────────────

export function exportFilename(version: string | null): string {
  const scope = version ? `v${version.replace(/[^a-zA-Z0-9._-]+/g, "_")}` : "all";
  return `lmbrain-kit-feedback-${scope}.json`;
}

export function feedbackExportContent(report: KitFeedbackReport, version: string | null): string {
  const notes = version === null ? report.notes : report.notes.filter((note) => note.lmbrain_version === version);
  const exportedIds = new Set(notes.map((note) => note.id));
  return JSON.stringify(
    {
      schema_version: "1",
      source_report: report.path,
      scope: version === null ? "all" : "version",
      lmbrain_version: version,
      notes,
      resolutions: (report.resolutions ?? []).filter((event) => exportedIds.has(event.note_id)),
      note_statuses: (report.note_statuses ?? []).filter((status) => exportedIds.has(status.note_id)),
    },
    null,
    2,
  );
}
