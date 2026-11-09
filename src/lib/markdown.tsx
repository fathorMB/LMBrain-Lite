import "./markdown.css";
import { useLayoutEffect, useMemo, useRef } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import rehypeSanitize from "rehype-sanitize";
import type { Components } from "react-markdown";
import { preprocessWikilinksToMarkdown } from "./remark-wikilinks";
import { headingSlug, nodeText } from "./headings";

interface MarkdownRendererProps {
  content: string;
  onWikilinkClick?: (target: string) => void;
  /** Set of known/resolved wikilink targets (lowercase). */
  resolvedTargets?: Set<string>;
  className?: string;
  /** Flatten block markup for a measured, inline-only card preview. */
  inline?: boolean;
  /** Give the h1-h3 headings an id from their text, for an outline and for `[[page#heading]]` links. */
  headingIds?: boolean;
}

/**
 * Custom link handler that intercepts `#wikilink:` fragment URLs
 * and renders them as local navigation controls.
 *
 * Fragment-only URLs (starting with `#`) are always allowed by the
 * default rehype-sanitize schema, so no schema extension is needed.
 */
function WikilinkHandler({
  href,
  children,
  onWikilinkClick,
  resolvedTargets,
}: {
  href?: string;
  children?: React.ReactNode;
  onWikilinkClick?: (target: string) => void;
  resolvedTargets?: Set<string>;
}) {
  if (href?.startsWith("#wikilink:")) {
    const target = decodeURIComponent(href.slice(10));
    // `[[page#heading]]` resolves through its page.
    const page = target.split("#")[0] ?? target;
    const isResolved = resolvedTargets?.has(page.toLowerCase()) || resolvedTargets?.has(target.toLowerCase());

    if (isResolved) {
      // Resolved wikilink: clickable navigation control
      return (
        <span
          onClick={(e) => {
            e.preventDefault();
            onWikilinkClick?.(target);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              onWikilinkClick?.(target);
            }
          }}
          tabIndex={0}
          role="button"
          aria-label={`Navigate to ${target}`}
          className="lt-wikilink-resolved"
          data-wikilink={target}
        >
          {children || target}
        </span>
      );
    }

    // Unresolved wikilink: muted, non-interactive text
    return (
      <span
        className="lt-wikilink-missing"
        title={`Unresolved link: ${target}`}
      >
        {children || target}
      </span>
    );
  }
  // Regular external link
  return (
    <a
      href={href}
      target="_blank"
      rel="noopener noreferrer"
      className="lt-markdown-3"
    >
      {children}
    </a>
  );
}

const defaultComponents: Components = {
  a: ({ href, children }) => (
    <WikilinkHandler href={href} onWikilinkClick={undefined}>
      {children}
    </WikilinkHandler>
  ),
  code: ({ className, children, ...props }) => {
    const isInline = !className;
    if (isInline) {
      return (
        <code
          className="lt-markdown-4"
          {...props}
        >
          {children}
        </code>
      );
    }
    return (
      <pre
        className="lt-markdown-5"
      >
        <code {...props}>{children}</code>
      </pre>
    );
  },
  table: ({ children }) => (
    <div className="lt-markdown-6">
      <table
        className="lt-markdown-7"
      >
        {children}
      </table>
    </div>
  ),
  th: ({ children }) => (
    <th
      className="lt-markdown-8"
    >
      {children}
    </th>
  ),
  td: ({ children }) => (
    <td
      className="lt-markdown-9"
    >
      {children}
    </td>
  ),
  blockquote: ({ children }) => (
    <div
      className="lt-markdown-quote"
    >
      {children}
    </div>
  ),
  ul: ({ children }) => (
    <ul className="lt-markdown-11">
      {children}
    </ul>
  ),
  ol: ({ children }) => (
    <ol className="lt-markdown-11">
      {children}
    </ol>
  ),
  h1: ({ children }) => (
    <h1
      className="lt-markdown-12"
    >
      {children}
    </h1>
  ),
  h2: ({ children }) => (
    <h2
      className="lt-markdown-13"
    >
      {children}
    </h2>
  ),
  h3: ({ children }) => (
    <h3
      className="lt-markdown-14"
    >
      {children}
    </h3>
  ),
  p: ({ children }) => (
    <p
      className="lt-markdown-15"
    >
      {children}
    </p>
  ),
  hr: () => (
    <div
      className="lt-markdown-16"
    />
  ),
};

const INLINE_ELEMENTS = ["a", "strong", "em", "code", "del", "br"];
const REMARK_PLUGINS = [remarkGfm];
const REHYPE_PLUGINS = [rehypeSanitize];

export function MarkdownRenderer({
  content,
  onWikilinkClick,
  resolvedTargets,
  className,
  inline = false,
  headingIds = false,
}: MarkdownRendererProps) {
  // The components stay the same object between renders: a new object makes
  // React mount every link and heading again, and a focused link loses focus.
  // The click handler changes often, so the components read it through a ref.
  const clickRef = useRef(onWikilinkClick);
  useLayoutEffect(() => {
    clickRef.current = onWikilinkClick;
  }, [onWikilinkClick]);

  const components = useMemo<Partial<Components>>(
    () => ({
      ...defaultComponents,
      ...(inline ? { code: ({ children }: React.PropsWithChildren) => <code>{children}</code> } : {}),
      a: ({ href, children }) => (
        <WikilinkHandler href={href} onWikilinkClick={(target) => clickRef.current?.(target)} resolvedTargets={resolvedTargets}>
          {children}
        </WikilinkHandler>
      ),
      ...(headingIds
        ? {
            h1: ({ children }: React.PropsWithChildren) => (
              <h1 id={headingSlug(nodeText(children))} className="lt-markdown-12">
                {children}
              </h1>
            ),
            h2: ({ children }: React.PropsWithChildren) => (
              <h2 id={headingSlug(nodeText(children))} className="lt-markdown-13">
                {children}
              </h2>
            ),
            h3: ({ children }: React.PropsWithChildren) => (
              <h3 id={headingSlug(nodeText(children))} className="lt-markdown-14">
                {children}
              </h3>
            ),
          }
        : {}),
    }),
    [inline, headingIds, resolvedTargets],
  );

  // Preprocess [[wikilinks]] to standard markdown links with #wikilink: fragment
  const processed = useMemo(() => preprocessWikilinksToMarkdown(content), [content]);

  return (
    <div className={className}>
      <ReactMarkdown
        remarkPlugins={REMARK_PLUGINS}
        rehypePlugins={REHYPE_PLUGINS}
        components={components}
        allowedElements={inline ? INLINE_ELEMENTS : undefined}
        unwrapDisallowed={inline}
      >
        {processed}
      </ReactMarkdown>
    </div>
  );
}
