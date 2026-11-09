import type { WikiDocument, WikiNode } from "../../types";
import { parseLogTime } from "../../lib/logTime";

/** How long the "recently changed" dot of the tree stays, in hours. It fades over that time. */
export const RECENT_HOURS = 24;

/** The words a person reads in a minute, for the reading time. */
const WORDS_PER_MINUTE = 220;

export function readingMinutes(words: number): number {
  return Math.max(1, Math.round(words / WORDS_PER_MINUTE));
}

/** The documents by tree path and by wikilink name (lowercase). */
export interface DocumentIndex {
  byPath: Map<string, WikiDocument>;
  byName: Map<string, WikiDocument>;
}

export function indexDocuments(documents: WikiDocument[]): DocumentIndex {
  return {
    byPath: new Map(documents.map((document) => [document.path, document])),
    byName: new Map(documents.map((document) => [document.name.toLowerCase(), document])),
  };
}

/** The document of a page path from the backend: the page path can be absolute; the tree path is its end. */
export function documentForPage(index: DocumentIndex, pagePath: string): WikiDocument | null {
  const normalized = pagePath.replace(/\\/g, "/");
  for (const [path, document] of index.byPath) {
    if (normalized === path || normalized.endsWith(`/${path}`)) return document;
  }
  return null;
}

/** The document that a wikilink target names: `page` or `page#heading`. */
export function documentForLink(index: DocumentIndex, target: string): WikiDocument | null {
  const page = (target.split("#")[0] ?? target).trim().toLowerCase().replace(/\.md$/, "");
  return index.byName.get(page) ?? null;
}

/** The heading part of `page#heading`, or null. */
export function linkHeading(target: string): string | null {
  const hash = target.indexOf("#");
  return hash >= 0 ? target.slice(hash + 1).trim() || null : null;
}

/** The time of the last change: the log line when it names the file, otherwise the file time. */
export function lastChange(document: WikiDocument): { at: string | null; by: string | null } {
  if (document.changed_at && (!document.modified || document.changed_at >= document.modified)) {
    return { at: document.changed_at, by: document.changed_by };
  }
  return { at: document.modified ?? document.changed_at, by: document.modified ? null : document.changed_by };
}

/** The opacity of the "recently changed" dot: 1 just after the change, 0 after a day. */
export function recentFade(modified: string | null | undefined, now: Date = new Date()): number {
  const at = modified ? parseLogTime(modified) : null;
  if (!at) return 0;
  const hours = (now.getTime() - at.getTime()) / 3_600_000;
  if (hours < 0) return 1;
  return hours >= RECENT_HOURS ? 0 : 1 - hours / RECENT_HOURS;
}

/** The documents with the most backlinks first. Documents without backlinks are left out. */
export function mostLinked(documents: WikiDocument[], limit = 5): WikiDocument[] {
  return documents
    .filter((document) => document.backlinks.length > 0)
    .sort((a, b) => b.backlinks.length - a.backlinks.length || a.name.localeCompare(b.name))
    .slice(0, limit);
}

/**
 * The tree with only the files whose name or path contains `query`, and
 * the folders on the way to them. `null` when nothing matches. An empty
 * query gives the tree as it is.
 */
export function filterTree(node: WikiNode, query: string): WikiNode | null {
  const needle = query.trim().toLowerCase();
  if (!needle) return node;
  if (node.kind === "file") {
    return node.name.toLowerCase().includes(needle) || node.path.toLowerCase().includes(needle) ? node : null;
  }
  const children = node.children.map((child) => filterTree(child, needle)).filter((child): child is WikiNode => child !== null);
  return children.length > 0 ? { ...node, children, count: children.reduce((all, child) => all + (child.kind === "file" ? 1 : (child.count ?? 0)), 0) } : null;
}

export interface TreeRow {
  node: WikiNode;
  level: number;
  parent: string | null;
}

/** The rows that the tree shows, in order: the children of the root and the children of each open folder. */
export function visibleRows(root: WikiNode, isOpen: (path: string) => boolean): TreeRow[] {
  const rows: TreeRow[] = [];
  const walk = (node: WikiNode, level: number, parent: string | null) => {
    for (const child of node.children) {
      rows.push({ node: child, level, parent });
      if (child.kind !== "file" && isOpen(child.path)) walk(child, level + 1, child.path);
    }
  };
  walk(root, 1, null);
  return rows;
}

/** The icon of a tree folder. */
export function folderIcon(kind: WikiNode["kind"]): string {
  switch (kind) {
    case "knowledge":
      return "wiki";
    case "milestones":
      return "roadmap";
    case "skills":
      return "skills";
    case "dreams":
      return "dreams";
    case "memory":
      return "memory";
    case "reports":
      return "insights";
    default:
      return "folder";
  }
}
