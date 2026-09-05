import "./WikiPageContent.css";
import { Icon } from "../Shared/Icon";
import { MarkdownRenderer } from "../../lib/markdown";
import { resolveWikilink } from "../../lib/wikilinks";
import type { WikiPage, WikiTree } from "../../types";

export interface WikiPageContentProps {
  currentPage: WikiPage | null;
  loading: boolean;
  resolvedTargets: Set<string>;
  tree: WikiTree | null;
  backlinks: string[];
  onNavigateToPage: (target: string) => void;
}

function InfoRow({
  label,
  value,
  mono,
}: {
  label: string;
  value: string;
  mono?: boolean;
}) {
  return (
    <div
      className="lt-wiki-page-content-1"
    >
      <span className="lt-wiki-page-content-2">
        {label}
      </span>
      <span
        className={["lt-wiki-page-content-6", (mono ? "lt-wiki-page-content-3" : "lt-wiki-page-content-3"), (mono ? "lt-wiki-page-content-4" : "lt-wiki-page-content-5")].filter(Boolean).join(" ")}
      >
        {value}
      </span>
    </div>
  );
}

export function WikiPageContent({
  currentPage,
  loading,
  resolvedTargets,
  tree,
  backlinks,
  onNavigateToPage,
}: WikiPageContentProps) {
  return (
    <>
      {/* Center content */}
      <div className="lt-wiki-page-content-7">
        {loading ? (
          <div
            className="lt-wiki-page-content-8"
          >
            Loading…
          </div>
        ) : currentPage ? (
          <div
            className="lt-wiki-page-content-9"
          >
            <div
              className="lt-wiki-page-content-10"
            >
              <div
                className="lt-wiki-page-content-11"
              >
                {currentPage.path.split("/").slice(-2).join("/")}
              </div>
            </div>

            <h1
              className="lt-wiki-page-content-12"
            >
              {currentPage.name}
            </h1>

            <MarkdownRenderer
              content={currentPage.content_html}
              resolvedTargets={resolvedTargets}
              onWikilinkClick={onNavigateToPage}
            />
          </div>
        ) : (
          <div
            className="lt-wiki-page-content-8"
          >
            Select a file from the tree to view its content.
          </div>
        )}
      </div>

      {/* Right sidebar */}
      {currentPage && (
        <div
          className="lt-wiki-page-content-13"
        >
          <div
            className="lt-wiki-page-content-14"
          >
            Page info
          </div>
          <div
            className="lt-wiki-page-content-15"
          >
            {currentPage.updated && (
              <InfoRow label="Updated" value={currentPage.updated} />
            )}
            {currentPage.word_count && (
              <InfoRow
                label="Words"
                value={String(currentPage.word_count)}
                mono
              />
            )}
          </div>

          {/* Wikilinks (outgoing) */}
          {currentPage.wikilinks.length > 0 && (
            <>
              <div
                className="lt-wiki-page-content-16"
              >
                Wikilinks
              </div>
              <div
                className="lt-wiki-page-content-17"
              >
                {currentPage.wikilinks.map((link, i) => {
                  const resolved = tree ? resolveWikilink(link, tree.root) : null;
                  return (
                    <button
                      key={i}
                      type="button"
                      disabled={!resolved}
                      onClick={() => resolved && onNavigateToPage(link)}
                      className={["lt-wiki-page-content-22", (resolved ? "lt-wiki-page-content-18" : "lt-wiki-page-content-19"), (resolved ? "lt-wiki-page-content-20" : "lt-wiki-page-content-21")].filter(Boolean).join(" ")}
                    >
                      <Icon name={resolved ? "link" : "link_off"} size={14}
                        className={[(resolved ? "lt-wiki-page-content-18" : "lt-wiki-page-content-23")].filter(Boolean).join(" ")}
                       />
                      {link}
                    </button>
                  );
                })}
              </div>
            </>
          )}

          {/* Backlinks */}
          {backlinks.length > 0 && (
            <>
              <div
                className="lt-wiki-page-content-16"
              >
                Backlinks
              </div>
              <div
                className="lt-wiki-page-content-17"
              >
                {backlinks.map((bl, i) => (
                  <button
                    key={i}
                    type="button"
                    onClick={() => onNavigateToPage(bl)}
                    className="lt-wiki-page-content-24"
                  >
                    <Icon name="link" size={14}
                      className="lt-wiki-page-content-23"
                     />
                    {bl}
                  </button>
                ))}
              </div>
            </>
          )}
        </div>
      )}
    </>
  );
}
