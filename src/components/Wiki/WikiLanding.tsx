import { relativeTime } from "../../lib/logTime";
import type { WikiDocument } from "../../types";
import { Icon } from "../Shared/Icon";
import { EmptyState, KpiTile, SegmentBar, Skeleton, actorColor, seriesColor } from "../Viz";
import { lastChange, mostLinked } from "./model";

export interface WikiLandingProps {
  documents: WikiDocument[] | null;
  onOpen: (document: WikiDocument) => void;
}

/** What the Wiki shows before a document is open: the recent changes and the most linked documents. */
export function WikiLanding({ documents, onOpen }: WikiLandingProps) {
  if (documents === null) {
    return (
      <div className="lt-wlanding">
        <Skeleton variant="block" height={90} label="Loading the wiki" />
        <Skeleton variant="block" height={160} />
      </div>
    );
  }
  if (documents.length === 0) {
    return (
      <div className="lt-wlanding">
        <EmptyState
          illustration={<Icon name="wiki" size={26} />}
          title="The wiki is empty"
          hint="Ask the lead to write what it learns about the project into knowledge/. The documents show up here."
        />
      </div>
    );
  }

  const recent = documents.slice(0, 6);
  const linked = mostLinked(documents);
  const links = documents.reduce((all, document) => all + document.links.length, 0);
  const words = documents.reduce((all, document) => all + document.words, 0);
  const top = linked[0]?.backlinks.length ?? 1;

  return (
    <div className="lt-wlanding">
      <div className="lt-wlanding-kpis lt-stagger">
        <KpiTile label="Documents" value={documents.length} hint={`${new Set(documents.map((d) => d.folder || "root")).size} folders`} />
        <KpiTile label="Wikilinks" value={links} color="var(--violet)" hint="between the documents" />
        <KpiTile label="Words" value={words} color="var(--good)" hint={`about ${Math.max(1, Math.round(words / 220))} min of reading`} />
      </div>

      <section aria-label="Recently changed">
        <div className="lt-wsection-label">Recently changed</div>
        <ul className="lt-wrecent lt-stagger">
          {recent.map((document) => {
            const change = lastChange(document);
            return (
              <li key={document.path}>
                <button type="button" className="lt-wcard" onClick={() => onOpen(document)}>
                  <span className="lt-wcard-folder">{document.folder || "root"}</span>
                  <span className="lt-wcard-title">{document.name}</span>
                  <span className="lt-wcard-meta">
                    {change.at ? `changed ${relativeTime(change.at)}` : "not changed yet"}
                    {change.by && (
                      <>
                        {" by "}
                        <b style={{ color: actorColor(change.by) }}>{change.by}</b>
                      </>
                    )}
                  </span>
                  {document.excerpt && <span className="lt-wcard-excerpt">{document.excerpt}</span>}
                </button>
              </li>
            );
          })}
        </ul>
      </section>

      <section aria-label="Most linked">
        <div className="lt-wsection-label">Most linked</div>
        {linked.length === 0 ? (
          <div className="lt-dim lt-wnone">No document links to another one yet. The lead links them with [[wikilinks]].</div>
        ) : (
          <ol className="lt-wlinked">
            {linked.map((document, index) => (
              <li key={document.path}>
                <button type="button" onClick={() => onOpen(document)}>
                  <span className="lt-wlinked-name">{document.name}</span>
                  <SegmentBar
                    segments={[{ label: "backlinks", value: document.backlinks.length, color: seriesColor(index) }, { label: "rest", value: top - document.backlinks.length, color: "transparent" }]}
                    ariaLabel={`${document.name}: ${document.backlinks.length} backlinks`}
                    height={6}
                  />
                  <span className="lt-wlinked-n">{document.backlinks.length}</span>
                </button>
              </li>
            ))}
          </ol>
        )}
      </section>
    </div>
  );
}
