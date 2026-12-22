import { scaleLinear } from "d3-scale";
import type { CodeFile, CodeNote, CodeSnapshot, CodeTotals } from "../../types";
import { seriesColor } from "../Viz";

// The data model of the Code analysis page (#36): pure functions on the
// snapshots that the sidecar writes (#35).

export type Chapter = "map" | "growth" | "risk" | "structure" | "coupling";
export type Lens = "area" | "language" | "complexity" | "churn" | "tests";

export const CHAPTERS: Array<{ id: Chapter; label: string }> = [
  { id: "map", label: "Code map" },
  { id: "growth", label: "Growth" },
  { id: "risk", label: "Risk" },
  { id: "structure", label: "Structure" },
  { id: "coupling", label: "Change coupling" },
];

export const LENSES: Array<{ id: Lens; label: string }> = [
  { id: "area", label: "Area" },
  { id: "language", label: "Language" },
  { id: "complexity", label: "Complexity" },
  { id: "churn", label: "Churn" },
  { id: "tests", label: "Tests" },
];

export function isChapter(value: string): value is Chapter {
  return CHAPTERS.some((chapter) => chapter.id === value);
}

export function isLens(value: string | undefined): value is Lens {
  return LENSES.some((lens) => lens.id === value);
}

/** One position of the time scrubber: a milestone snapshot, or the current snapshot ("Now"). */
export interface CodePoint {
  key: string;
  label: string;
  milestone: string | null;
  snapshot: CodeSnapshot;
  note: CodeNote | null;
}

export interface AreaInfo {
  id: string;
  name: string;
  description: string;
  color: string;
}

/** The area id of the files that no area pattern matches. */
export const UNMAPPED = "(unmapped)";

/**
 * The positions of the scrubber, oldest first. The current snapshot is a
 * position of its own ("Now") only when it is not the snapshot of the last milestone.
 */
export function buildPoints(
  milestones: Array<{ snapshot: CodeSnapshot; note: CodeNote | null }>,
  current: CodeSnapshot | null,
  currentNote: CodeNote | null,
): CodePoint[] {
  const points: CodePoint[] = milestones.map(({ snapshot, note }) => {
    const milestone = snapshot.milestone ?? "?";
    return { key: milestone, label: milestone, milestone, snapshot, note };
  });
  const last = points[points.length - 1];
  if (current && (!last || !current.commit || current.commit !== last.snapshot.commit)) {
    points.push({ key: "now", label: "Now", milestone: null, snapshot: current, note: currentNote });
  } else if (last && current) {
    // The same commit: the current snapshot has the full detail and the newest notes.
    const snapshot = last.snapshot.quality || last.snapshot.git ? last.snapshot : { ...current, milestone: last.milestone };
    points[points.length - 1] = { ...last, snapshot, note: last.note ?? currentNote };
  }
  return points;
}

/** The newest snapshot that has git or quality data. The lenses and the chapters about risk use it. */
export function detailSnapshot(points: CodePoint[]): CodeSnapshot | null {
  for (let index = points.length - 1; index >= 0; index -= 1) {
    const snapshot = points[index]?.snapshot;
    if (snapshot && (snapshot.git || snapshot.quality)) return snapshot;
  }
  return null;
}

/** The areas of all the snapshots. The newest snapshot gives the order, thus an area keeps its colour. */
export function areaList(points: CodePoint[]): AreaInfo[] {
  const areas: AreaInfo[] = [];
  const seen = new Set<string>();
  let unmapped = false;
  for (let index = points.length - 1; index >= 0; index -= 1) {
    const snapshot = points[index]?.snapshot;
    if (!snapshot) continue;
    for (const area of snapshot.areas) {
      if (seen.has(area.id)) continue;
      seen.add(area.id);
      areas.push({
        id: area.id,
        name: area.name,
        description: area.description,
        color: areas.length < 10 ? seriesColor(areas.length) : "var(--faint)",
      });
    }
    if (snapshot.files.some((file) => !file.area || !seen.has(file.area))) unmapped = true;
  }
  if (unmapped) areas.push({ id: UNMAPPED, name: "Unmapped", description: "Files that no area contains.", color: "var(--dim)" });
  return areas;
}

export function areaOf(file: CodeFile, known: Set<string>): string {
  return file.area && known.has(file.area) ? file.area : UNMAPPED;
}

export function fileSize(file: CodeFile): number {
  return file.code + file.test_code;
}

export function baseName(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}

// A script computes with these colours (d3 interpolators), thus they are hex values.
const LANGUAGE_HEX: Record<string, string> = {
  Rust: "#fb923c",
  TypeScript: "#5b8def",
  JavaScript: "#fbbf24",
  CSS: "#a78bfa",
  HTML: "#f472b6",
  Python: "#34d399",
};
const OTHER_LANGUAGE_HEX = "#6f7f8c";

export function languageColor(language: string): string {
  return LANGUAGE_HEX[language] ?? OTHER_LANGUAGE_HEX;
}

export const COMPLEXITY_RAMP = ["#123440", "#0ea5b7", "#fbbf24", "#f87171"];
export const CHURN_RAMP = ["#13222c", "#1f6f86", "#22d3ee", "#a78bfa"];
export const TESTS_RAMP = ["#f87171", "#fbbf24", "#34d399"];
export const COMPLEXITY_MAX = 140;
export const TESTS_MAX = 0.45;

function ramp(colors: string[], max: number): (value: number) => string {
  const top = max > 0 ? max : 1;
  const scale = scaleLinear<string>()
    .domain(colors.map((_, index) => (top * index) / (colors.length - 1)))
    .range(colors)
    .clamp(true);
  return (value) => scale(value);
}

export const complexityColor = ramp(COMPLEXITY_RAMP, COMPLEXITY_MAX);
export const testsColor = ramp(TESTS_RAMP, TESTS_MAX);
export function churnColor(max: number): (value: number) => string {
  return ramp(CHURN_RAMP, max);
}

/** The share of the values that are not larger than `value`, 0..1. */
export function pctRank(values: number[], value: number): number {
  if (values.length === 0) return 0;
  return values.filter((item) => item <= value).length / values.length;
}

/** The value at the share `p` (0..1) of the sorted values. */
export function percentile(values: number[], p: number): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.min(sorted.length - 1, Math.floor(p * sorted.length))] ?? 0;
}

/** Complexity from which a file is in the hot zone. */
export const HOT_COMPLEXITY = 50;

/** The number of commits from which a file is in the hot zone: the 75th percentile. */
export function hotChurn(snapshot: CodeSnapshot): number {
  return percentile(snapshot.files.filter((file) => file.commits !== undefined).map((file) => file.commits ?? 0), 0.75);
}

/** The files that are complex and that change frequently. Empty for a snapshot without git or quality data. */
export function hotFiles(snapshot: CodeSnapshot): CodeFile[] {
  if (!snapshot.git || !snapshot.quality) return [];
  const churn = hotChurn(snapshot);
  return snapshot.files.filter((file) => (file.commits ?? 0) >= churn && (file.max_cognitive ?? 0) >= HOT_COMPLEXITY);
}

export function riskScore(file: CodeFile): number {
  return (file.commits ?? 0) * (file.max_cognitive ?? 0);
}

/**
 * True when two snapshots count the data files in the same way. Before 1.4.1
 * the data files were code (#112): the difference of the two rules is not a
 * change of the project.
 */
export function sameDataRule(previous: CodeTotals, current: CodeTotals): boolean {
  return (previous.data_lines === undefined) === (current.data_lines === undefined);
}

/** The positions of the first snapshots with a different rule for data files: the line of the code is not comparable there. */
export function dataRuleChanges(points: CodePoint[]): number[] {
  return points.flatMap((point, index) => {
    const before = points[index - 1];
    return before && !sameDataRule(before.snapshot.totals, point.snapshot.totals) ? [index] : [];
  });
}

export interface AreaDelta {
  id: string;
  name: string;
  delta: number;
}

/** How many code lines each area got or lost between two snapshots, largest change first. */
export function areaDeltas(previous: CodeSnapshot | null, current: CodeSnapshot): AreaDelta[] {
  const before = new Map((previous?.areas ?? []).map((area) => [area.id, area.code + area.test_code]));
  const deltas: AreaDelta[] = current.areas.map((area) => ({
    id: area.id,
    name: area.name,
    delta: area.code + area.test_code - (before.get(area.id) ?? 0),
  }));
  for (const area of previous?.areas ?? []) {
    if (!current.areas.some((item) => item.id === area.id)) deltas.push({ id: area.id, name: area.name, delta: -(area.code + area.test_code) });
  }
  return deltas.filter((item) => item.delta !== 0).sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta));
}

/** `+1,940` / `−120`. */
export function signed(value: number): string {
  const text = Math.abs(Math.round(value)).toLocaleString("en-US");
  return value < 0 ? `−${text}` : `+${text}`;
}

/** The prompt that asks the lead to write the notes of a snapshot. */
export function notesPrompt(milestone: string | null): string {
  const target = milestone ? `the code snapshot of ${milestone}` : "the current code snapshot";
  return `Read ${target} with lite_code_snapshot. Then write the guided tour for the Code analysis page with lite_code_note_set: four to six steps, each with a title, a short body, a figure and a focus (chapter, lens, area, file or pair).`;
}

/** The prompt that asks the lead to record a dream about a file. */
export function dreamPrompt(file: CodeFile, point: CodePoint): string {
  const facts = [
    `${fileSize(file).toLocaleString("en-US")} lines`,
    file.commits !== undefined ? `${file.commits} commits` : null,
    file.max_cognitive !== undefined ? `max cognitive complexity ${file.max_cognitive}` : null,
  ].filter(Boolean);
  return `Capture a dream about ${file.path} (${facts.join(", ")}; code snapshot ${point.label}). Say what you would improve in this file and why. Do not change the code.`;
}
