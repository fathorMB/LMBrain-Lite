import "./markdown.css";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import rehypeSanitize from "rehype-sanitize";
import type { Components } from "react-markdown";
import { preprocessWikilinksToMarkdown } from "./remark-wikilinks";

interface MarkdownRendererProps {
  content: string;
  onWikilinkClick?: (target: string) => void;
  /** Set of known/resolved wikilink targets (lowercase). */
  resolvedTargets?: Set<string>;
  className?: string;
  /** Flatten block markup for a measured, inline-only card preview. */
  inline?: boolean;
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
    const isResolved = resolvedTargets?.has(target.toLowerCase());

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
          title={`Navigate to ${target}`}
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

export function MarkdownRenderer({
  content,
  onWikilinkClick,
  resolvedTargets,
  className,
  inline = false,
}: MarkdownRendererProps) {
  // Preprocess [[wikilinks]] to standard markdown links with #wikilink: fragment
  const processed = preprocessWikilinksToMarkdown(content);

  // Create components with the wikilink click handler and resolution context injected
  const components: Partial<Components> = {
    ...defaultComponents,
    ...(inline ? { code: ({ children }: React.PropsWithChildren) => <code>{children}</code> } : {}),
    a: ({ href, children }) => (
      <WikilinkHandler
        href={href}
        onWikilinkClick={onWikilinkClick}
        resolvedTargets={resolvedTargets}
      >
        {children}
      </WikilinkHandler>
    ),
  };

  return (
    <div className={className}>
      <ReactMarkdown
        remarkPlugins={[remarkGfm]}
        rehypePlugins={[rehypeSanitize]}
        components={components}
        allowedElements={inline ? ["a", "strong", "em", "code", "del", "br"] : undefined}
        unwrapDisallowed={inline}
      >
        {processed}
      </ReactMarkdown>
    </div>
  );
}
