import { useWorkspace } from "../../hooks/useWorkspace";
import { Card, Eyebrow } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { setRoadmapTarget } from "../Roadmap/target";
import { setVisualReviewTarget } from "../VisualReview/target";
import { useMilestoneReviews } from "../VisualReview/useMilestoneReviews";

/**
 * Pulse, gamedev: each milestone that waits for the operator, with a link to
 * the page of its verdict. A milestone without a visual review gets its
 * verdict on the Roadmap (#113).
 */
export function VisualReviewCard() {
  const { state, navigateTo } = useWorkspace();
  const waiting = state.currentWorkspace?.profile === "gamedev" ? (state.pulseData?.review_milestones ?? []) : [];
  const reviews = useMilestoneReviews(waiting.map((milestone) => milestone.id), state.pulseData);

  if (waiting.length === 0) return null;

  return (
    <Card accent>
      <Eyebrow>Waiting for your review</Eyebrow>
      <ul className="lt-pulse-review">
        {waiting.map((milestone) => {
          const records = reviews?.byMilestone.get(milestone.id) ?? [];
          const defects = records.reduce((sum, review) => sum + review.defects.length, 0);
          return (
            <li key={milestone.id}>
              <span>
                {milestone.id} · {milestone.title}
                {records.length > 0 && (
                  <small className="lt-dim">
                    {defects} open defect{defects === 1 ? "" : "s"} recorded.
                  </small>
                )}
              </span>
              {records.length > 0 ? (
                <button
                  type="button"
                  className="lt-btn lt-btn--primary"
                  aria-label={`Open Visual review for ${milestone.id}`}
                  onClick={() => {
                    setVisualReviewTarget(milestone.id);
                    navigateTo("visual-review");
                  }}
                >
                  <Icon name="visibility" size={14} /> Open Visual review
                </button>
              ) : (
                reviews && (
                  <button
                    type="button"
                    className="lt-btn lt-btn--primary"
                    aria-label={`Open Roadmap for ${milestone.id}`}
                    onClick={() => {
                      setRoadmapTarget(milestone.id);
                      navigateTo("roadmap");
                    }}
                  >
                    <Icon name="roadmap" size={14} /> Open Roadmap
                  </button>
                )
              )}
            </li>
          );
        })}
      </ul>
    </Card>
  );
}
