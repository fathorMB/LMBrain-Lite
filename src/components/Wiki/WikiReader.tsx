import { useEffect, useMemo, useRef, useState, type FocusEvent, type PointerEvent, type RefObject } from "react";
import { MarkdownRenderer } from "../../lib/markdown";
import { markdownOutline, type OutlineItem } from "../../lib/headings";
import { relativeTime } from "../../lib/logTime";
import type { WikiDocument, WikiPage } from "../../types";
import { Icon } from "../Shared/Icon";
import { TooltipRows, actorColor, hideTooltip, showTooltip, showTooltipFor, useMotion } from "../Viz";
import { documentForLink, lastChange, readingMinutes, type DocumentIndex } from "./model";

const PREVIEW_OWNER = "wiki-link-preview";

function LinkPreview({ document }: { document: WikiDocument }) {
  return <TooltipRows title={document.name} rows={[["Folder", document.folder || "root"]]} note={document.excerpt || "No text yet."} />;
}

/** How far below the top of the reading area a heading still counts as the current one, in pixels. */
const ACTIVE_OFFSET = 96;

/** The heading of the outline that the operator reads: the last one above the top of the reading area. */
function useActiveHeading(scroller: RefObject<HTMLElement | null>, items: OutlineItem[], page: string): string | null {
  const [active, setActive] = useState<string | null>(null);
  useEffect(() => {
    const root = scroller.current;
    if (!root || items.length === 0) return;
    let frame = 0;
    const update = () => {
      frame = 0;
      const top = root.getBoundingClientRect().top + ACTIVE_OFFSET;
      let current = items[0]?.id ?? null;
      for (const item of items) {
        const element = document.getElementById(item.id);
        if (element && element.getBoundingClientRect().top <= top) current = item.id;
      }
      // At the end of the page the last heading is the current one, even when it cannot reach the top.
      if (root.scrollTop + root.clientHeight >= root.scrollHeight - 2) current = items[items.length - 1]?.id ?? current;
      setActive(current);
    };
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(update);
    };
    update();
    root.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      root.removeEventListener("scroll", onScroll);
      if (frame) cancelAnimationFrame(frame);
    };
  }, [scroller, items, page]);
  return active ?? items[0]?.id ?? null;
}

export interface WikiReaderProps {
  page: WikiPage;
  document: WikiDocument | null;
  index: DocumentIndex;
  resolvedTargets: Set<string>;
  /** A heading to show after the page opens. */
  anchor: string | null;
  onNavigate: (target: string) => void;
  onOpenDocument: (document: WikiDocument) => void;
}

/** One document: a comfortable measure, an outline that follows the reading, backlinks and link previews. */
export function WikiReader({ page, document, index, resolvedTargets, anchor, onNavigate, onOpenDocument }: WikiReaderProps) {
  const scroller = useRef<HTMLDivElement | null>(null);
  const outline = useMemo(() => markdownOutline(page.content_html), [page.content_html]);
  const active = useActiveHeading(scroller, outline, page.path);
  const motion = useMotion();
  const change = document ? lastChange(document) : null;
  const words = document?.words ?? page.word_count ?? 0;

  // A new page starts at the top, or at the heading that the link names.
  useEffect(() => {
    const root = scroller.current;
    if (!root) return;
    const target = anchor ? globalThis.document.getElementById(anchor) : null;
    if (target) target.scrollIntoView?.({ block: "start", behavior: motion.enabled ? "smooth" : "auto" });
    else root.scrollTop = 0;
  }, [page.path, anchor, motion.enabled]);

  useEffect(() => () => hideTooltip(PREVIEW_OWNER), [page.path]);

  const linkTarget = (element: EventTarget) => (element instanceof Element ? element.closest<HTMLElement>("[data-wikilink]") : null);
  const preview = (link: HTMLElement) => {
    const target = documentForLink(index, link.dataset.wikilink ?? "");
    return target ? <LinkPreview document={target} /> : null;
  };
  const onPointerOver = (event: PointerEvent<HTMLElement>) => {
    const link = linkTarget(event.target);
    const content = link ? preview(link) : null;
    if (content) showTooltip(content, event.clientX, event.clientY, PREVIEW_OWNER);
  };
  const onPointerOut = (event: PointerEvent<HTMLElement>) => {
    if (linkTarget(event.target)) hideTooltip(PREVIEW_OWNER);
  };
  const onFocus = (event: FocusEvent<HTMLElement>) => {
    const link = linkTarget(event.target);
    const content = link ? preview(link) : null;
    if (link && content) showTooltipFor(content, link, PREVIEW_OWNER);
  };

  return (
    <div className="lt-wreader">
      <div ref={scroller} className="lt-wreader-scroll">
        <article className="lt-wdoc" key={page.path} aria-label={page.name} onPointerOver={onPointerOver} onPointerOut={onPointerOut} onFocus={onFocus} onBlur={() => hideTooltip(PREVIEW_OWNER)}>
          <header className="lt-wdoc-head">
            <div className="lt-wdoc-crumb">
              <Icon name="wiki" size={12} />
              {document?.folder || "root"}
            </div>
            <h1>{page.name}</h1>
            <div className="lt-wdoc-meta">
              {change?.at && (
                <span>
                  changed {relativeTime(change.at)}
                  {change.by && (
                    <>
                      {" by "}
                      <b style={{ color: actorColor(change.by) }}>{change.by}</b>
                    </>
                  )}
                </span>
              )}
              <span>
                {words} words · {readingMinutes(words)} min read
              </span>
            </div>
          </header>

          <MarkdownRenderer content={page.content_html} resolvedTargets={resolvedTargets} onWikilinkClick={onNavigate} className="lt-wdoc-body" headingIds />

          <section className="lt-wbacklinks" aria-label="Backlinks">
            <div className="lt-wsection-label">
              Linked from <span className="lt-dim">{document?.backlinks.length ?? 0}</span>
            </div>
            {!document || document.backlinks.length === 0 ? (
              <div className="lt-dim lt-wnone">No document links here yet.</div>
            ) : (
              <ul>
                {document.backlinks.map((backlink) => {
                  const source = index.byPath.get(backlink.source);
                  return (
                    <li key={backlink.source}>
                      <button type="button" disabled={!source} onClick={() => source && onOpenDocument(source)}>
                        <span className="lt-wbacklink-name">
                          <Icon name="link" size={12} />
                          {backlink.source_name}
                        </span>
                        <span className="lt-wbacklink-sentence">{backlink.sentence}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        </article>
      </div>

      <aside className="lt-wrail" aria-label="On this page">
        {outline.length > 0 && (
          <nav aria-label="Outline" className="lt-woutline">
            <div className="lt-wsection-label">On this page</div>
            <ul>
              {outline.map((item) => (
                <li key={item.id} className={`lt-woutline-${item.level}`}>
                  <a
                    href={`#${item.id}`}
                    aria-current={active === item.id ? "location" : undefined}
                    className={active === item.id ? "lt-woutline-active" : undefined}
                    onClick={(event) => {
                      event.preventDefault();
                      globalThis.document.getElementById(item.id)?.scrollIntoView?.({ block: "start", behavior: motion.enabled ? "smooth" : "auto" });
                    }}
                  >
                    {item.text}
                  </a>
                </li>
              ))}
            </ul>
          </nav>
        )}
        {document && document.links.length > 0 && (
          <div className="lt-woutgoing">
            <div className="lt-wsection-label">Links to</div>
            <ul>
              {document.links.map((link) => {
                const target = documentForLink(index, link);
                return (
                  <li key={link}>
                    <button type="button" disabled={!target} className={target ? undefined : "lt-woutgoing-missing"} onClick={() => target && onOpenDocument(target)}>
                      <Icon name="link" size={12} />
                      {link}
                      {!target && <span className="lt-dim"> · missing</span>}
                    </button>
                  </li>
                );
              })}
            </ul>
          </div>
        )}
      </aside>
    </div>
  );
}
