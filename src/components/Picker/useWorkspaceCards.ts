import { useEffect, useRef, useState } from "react";
import { getWorkspaceCard } from "../../lib/commands";
import type { WorkspaceCard } from "../../types";

/**
 * The cards of the workspaces at `paths`. The picker gives only the paths of
 * the visible cards, so the app reads only those workspaces, once each while
 * the picker is open. A card that cannot be read stays out of the map: the
 * picker then shows the recent entry.
 */
export function useWorkspaceCards(paths: string[]): { cards: Map<string, WorkspaceCard>; pending: Set<string> } {
  const key = paths.join("\n");
  const [cards, setCards] = useState<Map<string, WorkspaceCard>>(() => new Map());
  const [settled, setSettled] = useState<Set<string>>(() => new Set());
  const requested = useRef(new Set<string>());
  // A request stays useful when the list changes, so only unmount drops its result.
  const mounted = useRef(true);

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  useEffect(() => {
    for (const path of key ? key.split("\n") : []) {
      if (requested.current.has(path)) continue;
      requested.current.add(path);
      getWorkspaceCard(path)
        .then((card) => {
          if (mounted.current && card) setCards((all) => new Map(all).set(path, card));
        })
        .catch(() => {})
        .finally(() => {
          if (mounted.current) setSettled((all) => new Set(all).add(path));
        });
    }
  }, [key]);

  const pending = new Set(paths.filter((path) => !settled.has(path)));
  return { cards, pending };
}
