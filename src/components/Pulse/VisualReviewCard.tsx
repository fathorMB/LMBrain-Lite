import { useEffect, useState } from "react";
import { getVisualReviews } from "../../lib/commands";
import { useWorkspace } from "../../hooks/useWorkspace";
import { Card, Eyebrow } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import "./kitMigration.css";

export function VisualReviewCard() {
  const { state, navigateTo } = useWorkspace();
  const [defects, setDefects] = useState(0);
  const profile = state.currentWorkspace?.profile;
  const waiting = state.pulseData?.review_milestones ?? [];
  const ids = waiting.map((milestone) => milestone.id).join(",");

  useEffect(() => {
    if (profile !== "gamedev" || !ids) return;
    let alive = true;
    getVisualReviews()
      .then((data) => {
        if (!alive) return;
        const selected = new Set(ids.split(","));
        setDefects(data.reviews.filter((review) => selected.has(review.milestone_id)).reduce((sum, review) => sum + review.defects.length, 0));
      })
      .catch(() => {
        if (alive) setDefects(0);
      });
    return () => {
      alive = false;
    };
  }, [profile, ids]);

  if (profile !== "gamedev" || waiting.length === 0) return null;

  return (
    <Card accent>
      <Eyebrow>Waiting for your review</Eyebrow>
      <p className="lt-kitmig-summary">
        {waiting.map((milestone) => `${milestone.id} · ${milestone.title}`).join(", ")}<br />
        {defects} open defect{defects === 1 ? "" : "s"} recorded.
      </p>
      <button type="button" className="lt-btn lt-btn--primary" onClick={() => navigateTo("visual-review")}>
        <Icon name="visibility" size={14} /> Open Visual review
      </button>
    </Card>
  );
}
