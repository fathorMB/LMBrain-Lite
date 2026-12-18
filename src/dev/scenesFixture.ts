import type { SceneRun, ScenesData } from "../types";

const captures = ".lmbrain-lite/look/captures/M-07";

/** `?mock&scenes` shows a full Scenes page; `?mock&scenes=empty` shows a gamedev project without scenes. */
export function scenesFixture(empty = false): ScenesData {
  if (empty) return { file_found: false, scenes: [], marker: null };
  return {
    file_found: true,
    marker: { scene: "Scenes/Harbor", reason: "It has the approved harbor look of M-06 and the new roofs of M-07.", milestone_id: "M-07", by: "lead", date: "2026-12-17" },
    scenes: [
      {
        name: "Scenes/TestLot",
        purpose: "Lot layout, fences and the spawn of parked cars.",
        command: "\"C:\\Program Files\\Unity\\Hub\\Editor\\6000.0.30f1\\Editor\\Unity.exe\" -projectPath . -openScene Assets/Scenes/TestLot.unity",
        milestones: ["M-03"],
        last_capture: null,
        shots: [{ id: "lot-top", band: "building", camera_pose: "top" }],
        captures: [],
        state_of_the_art: false,
      },
      {
        name: "Scenes/Harbor",
        purpose: "The harbor at street level: the current look target.",
        command: "game.exe --scene Harbor --windowed",
        milestones: ["M-05", "M-06", "M-07"],
        last_capture: "2026-12-18T12:00:00+01:00",
        shots: [{ id: "harbor-front", band: "street", camera_pose: "player-start" }],
        captures: [
          { path: `${captures}/harbor.svg`, shot_id: "harbor-front", review_id: "VR-20261218-120000", milestone_id: "M-07", created: "2026-12-18T12:00:00+01:00" },
          { path: `${captures}/harbor-previous.svg`, shot_id: "harbor-front", review_id: "VR-20261217-120000", milestone_id: "M-07", created: "2026-12-17T12:00:00+01:00" },
        ],
        state_of_the_art: true,
      },
      {
        name: "Scenes/FoliageStress",
        purpose: "Many trees at 30 m to check the LOD of the crowns.",
        command: null,
        milestones: [],
        last_capture: null,
        shots: [],
        captures: [],
        state_of_the_art: false,
      },
    ],
  };
}

/** A finished run with output, for `?mock&scenes=run`. */
export function sceneRunFixture(id: number, scene: string, command: string, running: boolean): SceneRun {
  return {
    id,
    scene,
    command,
    pid: 4200 + id,
    started: new Date().toISOString(),
    running,
    exit_code: running ? null : 0,
    output: running ? "Loading the scene…\n" : "Loading the scene…\nScene ready in 3.2 s.\nThe window was closed.\n",
  };
}
