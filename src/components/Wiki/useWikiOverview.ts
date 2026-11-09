import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getWikiOverview } from "../../lib/commands";
import type { WikiDocument } from "../../types";

/** The documents of the wiki, newest first. Read again when a file of the brain changes. `null` while loading. */
export function useWikiOverview(): WikiDocument[] | null {
  const [documents, setDocuments] = useState<WikiDocument[] | null>(null);
  useEffect(() => {
    let alive = true;
    const load = () =>
      getWikiOverview()
        .then((overview) => {
          if (alive) setDocuments(overview?.documents ?? []);
        })
        .catch(() => {
          if (alive) setDocuments([]);
        });
    void load();
    const subscription = listen("file-changed", () => void load()).catch(() => () => {});
    return () => {
      alive = false;
      void subscription.then((unlisten) => unlisten());
    };
  }, []);
  return documents;
}
