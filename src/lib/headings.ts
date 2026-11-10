import { isValidElement, type ReactNode } from "react";

/** `Request flow` → `request-flow`: the id of a heading, and the anchor of `[[page#Request flow]]`. */
export function headingSlug(text: string): string {
  return (
    "h-" +
    text
      .toLowerCase()
      .normalize("NFKD")
      .replace(/[̀-ͯ]/g, "")
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "")
  );
}

/** The text of rendered React children, for a heading id. */
export function nodeText(node: ReactNode): string {
  if (node === null || node === undefined || typeof node === "boolean") return "";
  if (typeof node === "string" || typeof node === "number") return String(node);
  if (Array.isArray(node)) return node.map(nodeText).join("");
  if (isValidElement<{ children?: ReactNode }>(node)) return nodeText(node.props.children);
  return "";
}

export interface OutlineItem {
  id: string;
  text: string;
  level: 2 | 3;
}

/** The h2 and h3 headings of a Markdown text, outside code blocks, in order. */
export function markdownOutline(markdown: string): OutlineItem[] {
  const items: OutlineItem[] = [];
  let inCode = false;
  for (const line of markdown.split("\n")) {
    if (line.trim().startsWith("```")) {
      inCode = !inCode;
      continue;
    }
    if (inCode) continue;
    const match = /^(#{2,3})\s+(.+?)\s*#*\s*$/.exec(line);
    if (!match) continue;
    // The rendered heading shows the text of a wikilink, not its brackets.
    const text = match[2]!.replace(/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]/g, (_m, target: string, label?: string) => (label ?? target).trim()).replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/[*_`]/g, "");
    items.push({ id: headingSlug(text), text, level: match[1]!.length as 2 | 3 });
  }
  return items;
}
