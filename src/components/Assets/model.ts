import type { AssetEntry } from "../../types";

export const ASSET_STATUSES = ["proposed", "generated", "imported", "in-review", "approved", "rejected"] as const;
export type AssetStatus = (typeof ASSET_STATUSES)[number];

export const STATUS_LABEL: Record<AssetStatus, string> = {
  proposed: "Proposed",
  generated: "Generated",
  imported: "Imported",
  "in-review": "In review",
  approved: "Approved",
  rejected: "Rejected",
};

/** The colour of each status, from the tokens of global.css. */
export const STATUS_COLOR: Record<AssetStatus, string> = {
  proposed: "var(--status-proposed)",
  generated: "var(--series-6)",
  imported: "var(--series-1)",
  "in-review": "var(--status-review)",
  approved: "var(--status-done)",
  rejected: "var(--status-blocked)",
};

export type Budgets = Record<string, number | undefined>;

export const FLAG_OVER = "over-budget";
export const FLAG_LICENCE = "no-licence";
export const FLAG_REVIEW = "in-review";

export function isStatus(value: string): value is AssetStatus {
  return (ASSET_STATUSES as readonly string[]).includes(value);
}

export function budgetOf(asset: AssetEntry, budgets: Budgets): number | null {
  return budgets[asset.class] ?? null;
}

export function isOverBudget(asset: AssetEntry, budgets: Budgets): boolean {
  const budget = budgetOf(asset, budgets);
  return asset.triangles !== null && budget !== null && asset.triangles > budget;
}

/** No licence, or a placeholder of the template. */
export function missingLicence(asset: AssetEntry): boolean {
  const licence = asset.licence.trim().toLowerCase();
  return licence === "" || licence === "unknown" || licence.startsWith("replace-with");
}

/** The share of the triangle budget, from 0. Above 1 is over budget. */
export function budgetShare(asset: AssetEntry, budgets: Budgets): number | null {
  const budget = budgetOf(asset, budgets);
  if (asset.triangles === null || budget === null || budget <= 0) return null;
  return asset.triangles / budget;
}

export function canCopyPrompt(asset: AssetEntry): boolean {
  return asset.source === "generator" && asset.prompt.trim() !== "";
}

export interface AssetTotals {
  total: number;
  byStatus: Record<AssetStatus, number>;
  /** The cost of the generator assets. */
  credits: number;
  noLicence: number;
  overBudget: number;
  inReview: number;
}

export function assetTotals(assets: AssetEntry[], budgets: Budgets): AssetTotals {
  const byStatus = Object.fromEntries(ASSET_STATUSES.map((status) => [status, 0])) as Record<AssetStatus, number>;
  for (const asset of assets) {
    if (isStatus(asset.status)) byStatus[asset.status] += 1;
  }
  return {
    total: assets.length,
    byStatus,
    credits: assets.filter((asset) => asset.source === "generator").reduce((sum, asset) => sum + asset.cost, 0),
    noLicence: assets.filter(missingLicence).length,
    overBudget: assets.filter((asset) => isOverBudget(asset, budgets)).length,
    inReview: byStatus["in-review"],
  };
}

export interface AssetFilter {
  query: string;
  classes: string[];
  sources: string[];
  flag: string;
}

export function matchesAsset(asset: AssetEntry, budgets: Budgets, filter: AssetFilter): boolean {
  const query = filter.query.trim().toLowerCase();
  if (query && ![asset.id, asset.name, asset.prompt, asset.generator ?? "", asset.licence].some((text) => text.toLowerCase().includes(query))) return false;
  if (filter.classes.length && !filter.classes.includes(asset.class)) return false;
  if (filter.sources.length && !filter.sources.includes(asset.source)) return false;
  if (filter.flag === FLAG_OVER) return isOverBudget(asset, budgets);
  if (filter.flag === FLAG_LICENCE) return missingLicence(asset);
  if (filter.flag === FLAG_REVIEW) return asset.status === "in-review";
  return true;
}

/** One column for each status, in board order. An asset with an unknown status is in no column. */
export function boardColumns(assets: AssetEntry[]): Array<{ status: AssetStatus; assets: AssetEntry[] }> {
  return ASSET_STATUSES.map((status) => ({
    status,
    assets: assets.filter((asset) => asset.status === status).sort((left, right) => (left.name || left.id).localeCompare(right.name || right.id)),
  }));
}

export function countBy(values: string[]): Map<string, number> {
  const counts = new Map<string, number>();
  for (const value of values) counts.set(value, (counts.get(value) ?? 0) + 1);
  return counts;
}

export function formatCount(value: number): string {
  return value.toLocaleString("en-US");
}
