import type { ApprovedShot, ApprovedVersion, LookBoardData, LookChecklist, LookReference } from "../../types";

/** The four parts of the board, one at a time. */
export type BoardPart = "art" | "references" | "approved" | "checklist";

export const PARTS: Array<{ value: BoardPart; label: string }> = [
  { value: "art", label: "Art direction" },
  { value: "references", label: "References" },
  { value: "approved", label: "Approved looks" },
  { value: "checklist", label: "Checklist" },
];

export function partCount(board: LookBoardData, part: BoardPart): number {
  switch (part) {
    case "art":
      return board.art_direction?.sections.length ?? 0;
    case "references":
      return board.references.length;
    case "approved":
      return board.approved.length;
    case "checklist":
      return classCount(board.checklist);
  }
}

export type ReferenceStatus = "valid" | "obsolete" | "unrecorded" | "missing";

export function referenceStatus(reference: LookReference): ReferenceStatus {
  if (reference.obsolete) return "obsolete";
  if (!reference.exists) return "missing";
  if (!reference.recorded) return "unrecorded";
  return "valid";
}

export const REFERENCE_STATUS_LABEL: Record<ReferenceStatus, string> = {
  valid: "valid",
  obsolete: "obsolete",
  unrecorded: "no record",
  missing: "picture missing",
};

export const REFERENCE_STATUS_PILL: Record<ReferenceStatus, string> = {
  valid: "done",
  obsolete: "crit",
  unrecorded: "neutral",
  missing: "warn",
};

export function countReferences(references: LookReference[]): Map<ReferenceStatus, number> {
  const counts = new Map<ReferenceStatus, number>();
  for (const reference of references) {
    const status = referenceStatus(reference);
    counts.set(status, (counts.get(status) ?? 0) + 1);
  }
  return counts;
}

/** `all`, or one reference status. */
export function matchesReference(reference: LookReference, filter: string): boolean {
  return filter === "all" || referenceStatus(reference) === filter;
}

/** The file name of a path, for a caption. */
export function fileName(path: string): string {
  const normalized = path.replace(/\\/g, "/");
  return normalized.slice(normalized.lastIndexOf("/") + 1);
}

/** A palette colour that is safe to put in a style: `#rrggbb` only. */
export function safeColor(color: string): string | null {
  return /^#[0-9a-f]{6}$/i.test(color) ? color : null;
}

export interface SceneGroup {
  scene: string | null;
  shots: ApprovedShot[];
}

/** The approved shots by scene, in the order of the data. Shots without a scene come last. */
export function groupByScene(shots: ApprovedShot[]): SceneGroup[] {
  const groups: SceneGroup[] = [];
  for (const shot of shots) {
    const scene = shot.scene ?? null;
    const group = groups.find((item) => item.scene === scene);
    if (group) group.shots.push(shot);
    else groups.push({ scene, shots: [shot] });
  }
  return groups.sort((left, right) => Number(left.scene === null) - Number(right.scene === null));
}

/** The current baseline of a shot: its newest approved version. */
export function currentVersion(shot: ApprovedShot): ApprovedVersion | null {
  return shot.versions[shot.versions.length - 1] ?? null;
}

export function versionLabel(version: ApprovedVersion): string {
  const milestone = version.milestone_id ?? "no milestone";
  return version.approved ? `${milestone} · ${version.approved}` : `${milestone} · date not known`;
}

/** The two versions to compare first: the one before the current baseline, and the baseline. */
export function defaultComparison(shot: ApprovedShot): [number, number] {
  const last = Math.max(0, shot.versions.length - 1);
  return [Math.max(0, last - 1), last];
}

export function classCount(checklist: LookChecklist | null): number {
  return checklist?.groups.reduce((total, group) => total + group.classes.length, 0) ?? 0;
}

export function learnedCount(checklist: LookChecklist | null): number {
  return checklist?.groups.filter((group) => group.learned).reduce((total, group) => total + group.classes.length, 0) ?? 0;
}
