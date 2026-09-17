import type { AppView } from "../../types";

export interface NavItem {
  key: AppView;
  icon: string;
  label: string;
}

/** The Lite workspace pages, in sidebar order. Settings lives in the bottom group. */
export const NAV_ITEMS: NavItem[] = [
  { key: "pulse", icon: "pulse", label: "Pulse" },
  { key: "sessions", icon: "sessions", label: "Sessions" },
  { key: "wiki", icon: "wiki", label: "Wiki" },
  { key: "memory", icon: "memory", label: "Project Memory" },
  { key: "graph", icon: "graph", label: "Graph" },
  { key: "roadmap", icon: "roadmap", label: "Roadmap" },
  { key: "insights", icon: "insights", label: "Insights" },
  { key: "dreams", icon: "dreams", label: "Dream Journal" },
  { key: "feedback", icon: "feedback", label: "Kit Feedback" },
  { key: "design", icon: "design", label: "Design" },
  { key: "browser", icon: "browser", label: "Browser" },
  { key: "mcp", icon: "mcp", label: "MCP" },
  { key: "repository", icon: "repository", label: "Repository" },
  { key: "environment", icon: "environment", label: "Environment" },
  { key: "skills", icon: "skills", label: "Skills" },
];
