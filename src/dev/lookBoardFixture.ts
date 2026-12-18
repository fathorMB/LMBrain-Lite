import type { LookBoardData } from "../types";

const look = ".lmbrain-lite/look";

/** `?mock&look` shows a full board; `?mock&look=empty` shows a gamedev project without look files. */
export function lookBoardFixture(empty = false): LookBoardData {
  if (empty) return { art_direction: null, references: [], approved: [], checklist: null };
  return {
    art_direction: {
      path: `${look}/ART-DIRECTION.md`,
      title: "Art direction",
      intro: "Realistic harbor town at street level. No cartoon shapes.",
      template: false,
      palette: [
        { name: "Harbor water", color: "#168296", note: "water and wet glass" },
        { name: "Roof clay", color: "#c27658", note: "roof tiles, never saturated" },
        { name: "Sun", color: "#ffe3a1", note: "key light at noon" },
        { name: "Stone", color: "#425a70", note: "walls and kerbs" },
      ],
      sections: [
        { title: "Target", body: "A realistic harbor in late morning light. See `references/harbor-reference.svg`." },
        { title: "Palette", body: "- Harbor water `#168296`: water and wet glass\n- Roof clay `#c27658`: roof tiles, never saturated\n- Sun `#ffe3a1`: key light at noon\n- Stone `#425a70`: walls and kerbs" },
        { title: "Scale and axes", body: "1 unit = 1 m. Y is up, Z is forward. A door is 2.1 m high." },
        { title: "Materials and light", body: "Wet stone near the water. One warm key light and a cool sky fill." },
        { title: "Camera bands", body: "| Band | Distance |\n| --- | --- |\n| Street | 2–50 m |\n| Building | 50–400 m |" },
        { title: "Do not do", body: "- No outlines.\n- No thin tree crowns after a LOD pass." },
      ],
    },
    references: [
      { path: `${look}/references/harbor-reference.svg`, file: "harbor-reference.svg", note: "Roof rims stay visible against the sky.", band: "street", scene: "Scenes/Harbor", source: "Operator photo, 2026-11", obsolete: null, exists: true, recorded: true },
      { path: `${look}/references/harbor-dusk.svg`, file: "harbor-dusk.svg", note: "Dusk light study.", band: "building", scene: "Scenes/Harbor", source: "Store page", obsolete: { reason: "The target is late morning, not dusk.", by: "operator", date: "2026-12-10" }, exists: true, recorded: true },
      { path: `${look}/references/street-kerb.svg`, file: "street-kerb.svg", note: null, band: null, scene: null, source: null, obsolete: null, exists: true, recorded: false },
      { path: `${look}/references/foliage.png`, file: "foliage.png", note: "Dense crowns at 30 m.", band: "street", scene: "Scenes/FoliageStress", source: "M-61 study", obsolete: null, exists: false, recorded: true },
    ],
    approved: [
      {
        shot_id: "harbor-front",
        scene: "Scenes/Harbor",
        band: "street",
        versions: [
          { path: `${look}/approved/M-05/harbor-front-v1.svg`, milestone_id: "M-05", milestone_title: "Harbor palette", review_id: "VR-20261101-090000", approved: "2026-11-02" },
          { path: `${look}/approved/M-06/approved.svg`, milestone_id: "M-06", milestone_title: "Harbor structure", review_id: "VR-20261201-090000", approved: "2026-12-02" },
        ],
      },
      {
        shot_id: "street-kerb",
        scene: null,
        band: null,
        versions: [{ path: `${look}/references/street-kerb.svg`, milestone_id: null, milestone_title: null, review_id: null, approved: null }],
      },
    ],
    checklist: {
      path: `${look}/checklist.md`,
      groups: [
        { title: "General classes", learned: false, classes: [{ name: "Intersections between objects", source: null }, { name: "Scale and orientation", source: null }, { name: "Regression from the approved look", source: null }] },
        { title: "Project classes", learned: true, classes: [{ name: "Thin tree crowns after a LOD pass", source: "M-12 VR-20261218-120000" }, { name: "Roof rims merge with the sky", source: "M-07" }] },
      ],
    },
  };
}
