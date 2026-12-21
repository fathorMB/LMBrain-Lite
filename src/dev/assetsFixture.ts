import type { AssetBoardData, AssetEntry } from "../types";

function asset(entry: Partial<AssetEntry> & Pick<AssetEntry, "id" | "class" | "source" | "status">): AssetEntry {
  return {
    name: entry.id,
    generator: null,
    prompt: "",
    preview: null,
    path: null,
    triangles: null,
    licence: "",
    cost: 0,
    note: null,
    updated: "2026-12-17T10:00:00+01:00",
    by: "lead",
    ...entry,
  };
}

/** The Assets page: `?mock&assets` for the full state, `?mock&assets=empty` for the empty state. */
export function assetsFixture(empty = false): AssetBoardData {
  if (empty) return { manifest_found: false, assets: [], triangle_budgets: {}, classes_without_mesh: [], problems: [] };
  return {
    manifest_found: true,
    triangle_budgets: { prop: 10000, hero: 50000, building: 80000, foliage: 2500 },
    classes_without_mesh: ["ground_material"],
    problems: [],
    assets: [
      asset({ id: "lantern", name: "Harbor lantern", class: "prop", source: "generator", generator: "meshy", status: "proposed", prompt: "A rusty iron harbor lantern, low poly, warm glass, game ready, PBR" }),
      asset({ id: "net-pile", name: "Fishing net pile", class: "prop", source: "generator", generator: "kimi", status: "proposed", prompt: "A pile of green fishing nets with cork floats, stylized" }),
      asset({ id: "crate", name: "Wooden crate", class: "prop", source: "generator", generator: "meshy", status: "generated", prompt: "A wooden cargo crate with iron corners, low poly, 1 m cube", preview: "art/review/crate.svg", path: "art/review/crate.glb", triangles: 12800, licence: "Meshy Pro: commercial use", cost: 30 }),
      asset({ id: "pine", name: "Coast pine", class: "foliage", source: "procedural", generator: "tools/trees.py", status: "imported", preview: "art/review/pine.svg", path: "Assets/Foliage/pine.fbx", triangles: 1900, licence: "Project code" }),
      asset({ id: "warehouse", name: "Harbor warehouse", class: "building", source: "store", generator: "Unity Asset Store", status: "in-review", preview: "art/review/warehouse.svg", path: "Assets/Store/Warehouse/warehouse.prefab", triangles: 64000, licence: "", cost: 25, note: "Ready for review. The roof uses the harbor palette." }),
      asset({ id: "harbor-master", name: "Harbor master", class: "hero", source: "generator", generator: "meshy", status: "in-review", prompt: "A stocky harbor master in a blue coat, stylized proportions, T-pose, game ready", preview: "art/review/harbor-master.svg", path: "art/review/harbor-master.glb", triangles: 61500, licence: "Meshy Pro: commercial use", cost: 120 }),
      asset({ id: "bollard", name: "Mooring bollard", class: "prop", source: "operator", status: "approved", path: "Assets/Props/bollard.fbx", triangles: 900, licence: "Operator work", note: "Good silhouette at distance." }),
      asset({ id: "barrel", name: "Tar barrel", class: "prop", source: "generator", generator: "meshy", status: "approved", prompt: "A black tar barrel with rope handles, low poly", path: "Assets/Props/barrel.fbx", triangles: 2400, licence: "Meshy Pro: commercial use", cost: 20 }),
      asset({ id: "gull", name: "Sea gull", class: "prop", source: "generator", generator: "meshy", status: "rejected", prompt: "A sea gull in flight, low poly", triangles: 14800, licence: "Meshy Pro: commercial use", cost: 28, note: "The wings are too thick. Generate it again with a thinner wing.", by: "operator" }),
    ],
  };
}
