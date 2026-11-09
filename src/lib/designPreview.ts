/** A colour theme that the preview protocol can force on a mockup. */
export type DesignTheme = "light" | "dark";

declare global {
  interface Window {
    /** Dev mock only: the base URL that serves the sample mockups. */
    __LMBRAIN_DESIGN_BASE__?: string;
  }
}

/**
 * Tauri exposes custom URI scheme protocols as `http://<scheme>.localhost/`
 * only on Windows (and Android); Linux WebKitGTK and macOS WKWebView load
 * them as `<scheme>://localhost/`. Using the wrong form silently renders a
 * blank frame (issue #97).
 *
 * With `theme`, the first path segment is `~light` or `~dark`. The protocol
 * removes it and forces that theme on the HTML and CSS files. The relative
 * links of the mockup keep the segment, so each asset gets the same theme.
 *
 * Lives outside the component file so DesignView keeps exporting only
 * components (react-refresh/only-export-components).
 */
export function designPreviewUrl(
  entryPath: string,
  userAgent: string = navigator.userAgent,
  theme?: DesignTheme
) {
  const normalized = entryPath.replace(/\\/g, "/").replace(/^\/+/, "");
  const encoded = normalized.split("/").map(encodeURIComponent).join("/");
  const path = theme ? `~${theme}/${encoded}` : encoded;
  const base = typeof window !== "undefined" ? window.__LMBRAIN_DESIGN_BASE__ : undefined;
  if (base) return `${base}${path}`;
  const isWindows = /windows|win32|win64/i.test(userAgent);
  return isWindows
    ? `http://lmbrain-design.localhost/${path}`
    : `lmbrain-design://localhost/${path}`;
}
