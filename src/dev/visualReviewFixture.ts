import type { VisualReviewData } from "../types";

export function visualReviewFixture(empty = false): VisualReviewData {
  return {
    unreadable: [],
    milestones: empty ? [] : [
      { id: "M-07", title: "Harbor look", status: "review", priority: 7, total: 2, done: 2, blocked: 0, progress: 1 },
      { id: "M-06", title: "Harbor structure", status: "done", priority: 6, total: 1, done: 1, blocked: 0, progress: 1 },
      { id: "M-05", title: "Harbor palette", status: "done", priority: 5, total: 1, done: 1, blocked: 0, progress: 1 },
    ],
    approved: empty ? {} : {
      "M-05": { "harbor-front": ".lmbrain-lite/look/approved/M-05/old-approved.svg" },
      "M-06": { "harbor-front": ".lmbrain-lite/look/approved/M-06/approved.svg" },
      "M-07": { "harbor-front": ".lmbrain-lite/look/approved/M-07/not-approved.svg" },
    },
    reviews: empty ? [] : [
      {
        review_id: "VR-20261218-120000", milestone_id: "M-07", task_id: "T-02",
        shots: [{ id: "harbor-front", path: ".lmbrain-lite/look/captures/M-07/harbor.svg", reference: ".lmbrain-lite/look/references/harbor-reference.svg" }],
        references: [".lmbrain-lite/look/references/harbor-reference.svg"],
        checklist: { silhouette: "no defect found", "detail at distance": "Roof detail disappears", palette: "no defect found" },
        defects: [{ description: "The roof merges with the skyline.", triage: "Open a task for the roof rim." }],
        motion: "operator must judge the camera pan",
        not_verified: ["Camera pan in the engine"],
        critic_verdict: "One visual defect needs an operator decision.",
        created: "2026-12-18T12:00:00+01:00", path: ".lmbrain-lite/look/reviews/VR-20261218-120000.json",
        annotations: [],
      },
      {
        review_id: "VR-20261217-120000", milestone_id: "M-07", task_id: "T-01",
        shots: [{ id: "harbor-front", path: ".lmbrain-lite/look/captures/M-07/harbor-previous.svg", reference: ".lmbrain-lite/look/references/harbor-reference.svg" }],
        references: [".lmbrain-lite/look/references/harbor-reference.svg"],
        checklist: { silhouette: "no defect found" }, defects: [], motion: "verified at 60 fps", not_verified: [],
        critic_verdict: "No defect found.", created: "2026-12-17T12:00:00+01:00",
        path: ".lmbrain-lite/look/reviews/VR-20261217-120000.json", annotations: [],
      },
      {
        // An audio task: a sound, with no picture and no reference (#114).
        review_id: "VR-20261216-120000", milestone_id: "M-07", task_id: "T-03",
        shots: [{ id: "harbor-waves", path: ".lmbrain-lite/look/captures/M-07/harbor-waves.wav", reference: null }],
        references: [],
        checklist: { "level and clipping": "no defect found", "loop points": "no defect found" }, defects: [],
        motion: "operator must judge", not_verified: ["The critic cannot hear the sound"],
        critic_verdict: "The waveform has no clipping.", created: "2026-12-16T12:00:00+01:00",
        path: ".lmbrain-lite/look/reviews/VR-20261216-120000.json", annotations: [],
      },
      {
        // A feel task: a video, with a picture as its reference (#114).
        review_id: "VR-20261215-120000", milestone_id: "M-07", task_id: "T-04",
        shots: [{ id: "harbor-boat", path: ".lmbrain-lite/look/captures/M-07/harbor-boat.webm", reference: ".lmbrain-lite/look/references/harbor-reference.svg" }],
        references: [".lmbrain-lite/look/references/harbor-reference.svg"],
        checklist: { "delay between the input and the reaction": "operator must judge" }, defects: [],
        motion: "operator must judge", not_verified: ["The delay of the rudder"],
        critic_verdict: "The boat stops in the frames.", created: "2026-12-15T12:00:00+01:00",
        path: ".lmbrain-lite/look/reviews/VR-20261215-120000.json", annotations: [],
      },
    ],
  };
}
