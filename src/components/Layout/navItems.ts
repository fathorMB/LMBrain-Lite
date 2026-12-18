import type { AppView } from "../../types";

export interface NavItem {
  key: AppView;
  icon: string;
  label: string;
}

/** The Lite workspace pages, in sidebar order. Settings lives in the bottom group. */
export const NAV_ITEMS: NavItem[] = [
  { key: "pulse", icon: "pulse", label: "Pulse" },
  { key: "wiki", icon: "wiki", label: "Wiki" },
  { key: "memory", icon: "memory", label: "Project Memory" },
  { key: "roadmap", icon: "roadmap", label: "Roadmap" },
  { key: "insights", icon: "insights", label: "Insights" },
  { key: "code-analysis", icon: "code_analysis", label: "Code analysis" },
  { key: "dreams", icon: "dreams", label: "Dream Journal" },
  { key: "feedback", icon: "feedback", label: "Kit Feedback" },
  { key: "design", icon: "design", label: "Design" },
  { key: "visual-review", icon: "visibility", label: "Visual review" },
  { key: "look-board", icon: "palette", label: "Look board" },
  { key: "scenes", icon: "scenes", label: "Scenes" },
  { key: "performance", icon: "performance", label: "Performance" },
  { key: "assets", icon: "assets", label: "Assets" },
  { key: "mcp", icon: "mcp", label: "MCP" },
  { key: "repository", icon: "repository", label: "Repository" },
  { key: "environment", icon: "environment", label: "Environment" },
  { key: "skills", icon: "skills", label: "Skills" },
];

/** The pages that only a workspace with the gamedev profile has. */
export const GAMEDEV_VIEWS: ReadonlySet<AppView> = new Set<AppView>(["visual-review", "look-board", "scenes", "performance", "assets"]);

/** The sidebar pages for a workspace profile. */
export function visibleNavItems(profile: string | undefined | null): NavItem[] {
  return NAV_ITEMS.filter((item) => profile === "gamedev" || !GAMEDEV_VIEWS.has(item.key));
}
