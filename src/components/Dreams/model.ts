import type { Dream } from "../../types";
import { parseLogTime } from "../../lib/logTime";

/** The board columns, in the order a dream moves. A dream with another status goes to `other`. */
export const BOARD = [
  { status: "captured", label: "Captured", hint: "New, not reviewed yet" },
  { status: "triaged", label: "Triaged", hint: "Reviewed and kept" },
  { status: "promoted", label: "Promoted", hint: "Turned into planned work" },
  { status: "discarded", label: "Discarded", hint: "Reviewed and dropped" },
] as const;
export const OTHER_COLUMN = { status: "other", label: "Needs repair", hint: "Unknown status or malformed record" } as const;

export const CONFIDENCES = ["low", "medium", "high"] as const;

/** The column of a dream on the board. */
export function columnOf(dream: Dream): string {
  if (dream.malformed) return OTHER_COLUMN.status;
  return BOARD.some((column) => column.status === dream.status) ? dream.status : OTHER_COLUMN.status;
}

/** 0 (unknown) to 3 (high): the steps of the meter and the strength of the glow. */
export function confidenceLevel(confidence: string): number {
  const index = (CONFIDENCES as readonly string[]).indexOf(confidence);
  return index < 0 ? 0 : index + 1;
}

export function classificationIcon(classification: string): string {
  if (classification === "technical-debt") return "code_analysis";
  if (classification === "design-debt") return "design";
  return "help";
}

export function classificationLabel(classification: string): string {
  return classification.replace(/-/g, " ");
}

/** Whole days since the dream was captured, or null without a date. */
export function ageDays(dream: Dream, now: Date = new Date()): number | null {
  const at = parseLogTime(dream.created);
  return at ? Math.max(0, Math.floor((now.getTime() - at.getTime()) / 86_400_000)) : null;
}

export function ageLabel(days: number | null): string {
  if (days === null) return "no date";
  if (days === 0) return "today";
  if (days === 1) return "1 day";
  if (days < 60) return `${days} days`;
  return `${Math.round(days / 30)} months`;
}

export type ArtifactLink =
  | { kind: "roadmap"; label: string; milestone: string; task: string | null }
  | { kind: "code"; label: string; path: string }
  | { kind: "wiki"; label: string; target: string }
  | { kind: "text"; label: string };

const SOURCE_EXTENSIONS = /\.(rs|ts|tsx|js|jsx|mjs|cjs|py|go|java|kt|cs|cpp|c|h|hpp|rb|php|swift|css|scss|html|vue|svelte|sql|toml|json|ya?ml)$/i;

/**
 * Where a related artifact leads: a milestone or a task on the Roadmap, a
 * source file in Code analysis, a document of the kit in the Wiki, or plain
 * text when the app cannot tell.
 */
export function artifactLink(artifact: string): ArtifactLink {
  const label = artifact.trim();
  const task = /^(M-\d+)(?:\/(T-\d+))?$/i.exec(label);
  if (task) return { kind: "roadmap", label, milestone: task[1]!.toUpperCase(), task: task[2]?.toUpperCase() ?? null };
  if (SOURCE_EXTENSIONS.test(label) && !label.startsWith(".lmbrain-lite/")) return { kind: "code", label, path: label.replace(/^\.\//, "") };
  if (/\.md$/i.test(label) || label.startsWith(".lmbrain-lite/") || /^\[\[.+\]\]$/.test(label)) {
    const name = label.replace(/^\[\[|\]\]$/g, "").split("/").pop()!.replace(/\.md$/i, "");
    return { kind: "wiki", label, target: name };
  }
  return { kind: "text", label };
}

/** The prompt that asks the lead to plan a dream. The app copies it; the lead does the writing. */
export function planPrompt(dream: Dream): string {
  return [
    `Read the dream ${dream.id} at ${dream.path}: "${dream.title}".`,
    "Check that what it says is still true in the code and in the brain.",
    "If it is, propose how to act on it: a new proposed milestone with its tasks, or a task in an existing milestone. Tell me which one and why, and wait for my approval before you write it.",
    "When the work is planned, set the dream to promoted and name the milestone or the task. If it is not true any more, tell me, and set the dream to discarded with the reason.",
  ].join("\n");
}

export interface DreamFilter {
  kinds: string[];
  areas: string[];
  confidences: string[];
}

export function matchesFilter(dream: Dream, filter: DreamFilter): boolean {
  if (filter.kinds.length > 0 && !filter.kinds.includes(dream.classification)) return false;
  if (filter.areas.length > 0 && !filter.areas.includes(dream.area ?? "")) return false;
  if (filter.confidences.length > 0 && !filter.confidences.includes(dream.confidence)) return false;
  return true;
}

/** The first readable sentence of the body, for a card. */
export function preview(markdown: string): string {
  const text = markdown
    .replace(/```[\s\S]*?```/g, " ")
    .replace(/^#.*$/gm, " ")
    .replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_m, target: string, label?: string) => label ?? target)
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    // Bold and code marks go; an underscore stays, it is part of names like token_reused.
    .replace(/[*`>]/g, "")
    .replace(/\s+/g, " ")
    .trim();
  if (!text) return "No readable rationale.";
  return text.length > 160 ? `${text.slice(0, 157).trimEnd()}…` : text;
}

export function countBy(values: string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const value of values) counts.set(value, (counts.get(value) ?? 0) + 1);
  return counts;
}
