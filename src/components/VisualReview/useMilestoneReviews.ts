import { useEffect, useState } from "react";
import { getVisualReviews } from "../../lib/commands";
import type { LookReview } from "../../types";

export interface MilestoneReviews {
  byMilestone: Map<string, LookReview[]>;
  /** Why some records are not here. */
  problem: string | null;
}

/**
 * The visual reviews of each milestone in `ids`, or `null` while they load.
 * An error gives no reviews and a `problem`: the operator must always have an
 * action for a milestone in review (#113). A new `version` reads them again.
 */
export function useMilestoneReviews(ids: string[], version: unknown): MilestoneReviews | null {
  const key = ids.join(",");
  const [loaded, setLoaded] = useState<{ key: string; reviews: MilestoneReviews } | null>(null);

  useEffect(() => {
    if (!key) return;
    let alive = true;
    const show = (reviews: LookReview[], problem: string | null) => {
      if (!alive) return;
      const byMilestone = new Map<string, LookReview[]>(key.split(",").map((id) => [id, []]));
      for (const review of reviews) byMilestone.get(review.milestone_id)?.push(review);
      setLoaded({ key, reviews: { byMilestone, problem } });
    };
    getVisualReviews()
      .then((data) => show(data.reviews, data.unreadable.length > 0 ? `A review record cannot be read: ${data.unreadable.join(", ")}` : null))
      .catch((reason: unknown) => show([], `The review records cannot be read: ${reason instanceof Error ? reason.message : String(reason)}`));
    return () => {
      alive = false;
    };
  }, [key, version]);

  return loaded && loaded.key === key ? loaded.reviews : null;
}
