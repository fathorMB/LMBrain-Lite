import type { LogEntry, Skill } from "../../types";

export const RISKS = ["low", "medium", "high"] as const;
export type Risk = (typeof RISKS)[number] | "unknown";

export function riskOf(skill: Skill): Risk {
  const value = skill.risk?.trim().toLowerCase();
  return value === "low" || value === "medium" || value === "high" ? value : "unknown";
}

export const RISK_COLOR: Record<Risk, string> = { low: "var(--good)", medium: "var(--warn)", high: "var(--crit)", unknown: "var(--dim)" };

export function kindOf(skill: Skill): string {
  return skill.kind?.trim().toLowerCase() || "general";
}

const KIND_ICONS: Array<[RegExp, string]> = [
  [/verif|test|check/, "check_circle"],
  [/release|deploy|ship/, "download"],
  [/migrat|schema|data/, "schema"],
  [/diagnos|debug|investig/, "search"],
  [/maint|clean|update|upgrade/, "refresh"],
  [/review|audit|secur/, "shield"],
];

/** The icon of a verification kind. */
export function kindIcon(kind: string): string {
  return KIND_ICONS.find(([pattern]) => pattern.test(kind))?.[1] ?? "skills";
}

export function isActive(skill: Skill): boolean {
  return skill.status.trim().toLowerCase() === "active";
}

function plain(line: string): string {
  return line
    .replace(/^\s*(?:[-*+]|\d+[.)])\s+/, "")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/\*\*([^*]*)\*\*|__([^_]*)__/g, "$1$2")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .trim();
}

/** The first line of the procedure: the first text under `## Procedure`, else the first text of the body. */
export function procedureLead(body: string): string | null {
  const lines = body.split(/\r?\n/);
  const start = lines.findIndex((line) => /^#{1,6}\s+procedure\b/i.test(line.trim()));
  const pick = (from: number) => {
    let fenced = false;
    for (const line of lines.slice(from)) {
      const text = line.trim();
      if (text.startsWith("```")) {
        fenced = !fenced;
        continue;
      }
      if (fenced || !text || text.startsWith("#") || text.startsWith("---")) {
        if (from > 0 && /^#{1,2}\s/.test(text) && !/^#{1,6}\s+procedure\b/i.test(text)) return null;
        continue;
      }
      return plain(text) || null;
    }
    return null;
  };
  return (start >= 0 ? pick(start + 1) : null) ?? pick(0);
}

export function matchesSkill(skill: Skill, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return [skill.id, skill.title, skill.kind ?? "", skill.body, ...skill.tags, ...skill.applies_to, ...skill.commands].some((text) => text.toLowerCase().includes(needle));
}

export interface SkillFilter {
  risks: string[];
  kinds: string[];
  status: string;
}

export function matchesFilter(skill: Skill, filter: SkillFilter): boolean {
  if (filter.risks.length > 0 && !filter.risks.includes(riskOf(skill))) return false;
  if (filter.kinds.length > 0 && !filter.kinds.includes(kindOf(skill))) return false;
  if (filter.status === "active" && !isActive(skill)) return false;
  if (filter.status === "inactive" && isActive(skill)) return false;
  return true;
}

function fileStem(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/i, "");
}

function escape(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

/** The log lines that name the skill: its id, or its file name. Newest first, like the log. */
export function logMentions(skill: Skill, log: LogEntry[]): LogEntry[] {
  const names = [skill.id, fileStem(skill.path)].filter((name) => name.length >= 3).map(escape);
  if (names.length === 0) return [];
  const pattern = new RegExp(`(^|[^A-Za-z0-9_-])(${names.join("|")})(?![A-Za-z0-9_-])`, "i");
  return log.filter((entry) => pattern.test(entry.message) || (entry.target !== null && pattern.test(entry.target)));
}

export function countBy<T>(items: T[], key: (item: T) => string): Map<string, number> {
  const counts = new Map<string, number>();
  for (const item of items) counts.set(key(item), (counts.get(key(item)) ?? 0) + 1);
  return counts;
}
