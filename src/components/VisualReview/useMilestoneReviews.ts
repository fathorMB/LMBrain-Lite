import { useEffect, useState } from "react";
import { getVisualReviews } from "../../lib/commands";
import type { LookReview } from "../../types";

/**
 * The visual reviews of each milestone in `ids`, or `null` while they load.
 * An error gives no reviews: the operator must always have an action for a
 * milestone in review (#113). A new `version` reads them again.
 */
export function useMilestoneReviews(ids: string[], version: unknown): Map<string, LookReview[]> | null {
  const key = ids.join(",");
  const [loaded, setLoaded] = useState<{ key: string; reviews: Map<string, LookReview[]> } | null>(null);

  useEffect(() => {
    if (!key) return;
    let alive = true;
    const show = (reviews: LookReview[]) => {
      if (!alive) return;
      const byMilestone = new Map<string, LookReview[]>(key.split(",").map((id) => [id, []]));
      for (const review of reviews) byMilestone.get(review.milestone_id)?.push(review);
      setLoaded({ key, reviews: byMilestone });
    };
    getVisualReviews()
      .then((data) => show(data.reviews))
      .catch(() => show([]));
    return () => {
      alive = false;
    };
  }, [key, version]);

  return loaded && loaded.key === key ? loaded.reviews : null;
}
