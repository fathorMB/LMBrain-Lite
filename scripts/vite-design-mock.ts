// Dev-only Vite middleware for `?mock`: serves the sample mockups of
// `src/dev/designMockups/` as the preview protocol of the app does. The
// first path segment `~light` or `~dark` forces that theme, like the Rust
// handler in `src-tauri/src/commands/design.rs`.
import { readFile } from "node:fs/promises";
import { extname, join, normalize, sep } from "node:path";
import type { Plugin } from "vite";

export const MOCK_DESIGN_BASE = "/__mock-design/";
const DESIGN_PREFIX = ".lmbrain-lite/design/";
const QUERY = /\(\s*prefers-color-scheme\s*:\s*(light|dark)\s*\)/gi;
const TYPES: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".md": "text/markdown; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
};

function forceScheme(text: string, theme: string): string {
  return text.replace(QUERY, (_, value: string) => (value.toLowerCase() === theme ? "(min-width: 0px)" : "(max-width: 0.01px)"));
}

function forceHtml(html: string, theme: string): string {
  const script = `<script data-lmbrain-theme="${theme}">document.documentElement.setAttribute("data-theme","${theme}");document.documentElement.style.colorScheme="${theme}";</script>`;
  const head = /<head[^>]*>/i.exec(html);
  const at = head ? head.index + head[0].length : 0;
  return forceScheme(html.slice(0, at) + script + html.slice(at), theme);
}

export function designMockServer(): Plugin {
  return {
    name: "lmbrain-design-mock",
    apply: "serve",
    configureServer(server) {
      const base = join(server.config.root, "src", "dev", "designMockups");
      server.middlewares.use(MOCK_DESIGN_BASE, (req, res) => {
        void (async () => {
          let path = decodeURIComponent((req.url ?? "").split("?")[0]!.replace(/^\/+/, ""));
          let theme: string | null = null;
          const match = /^~(light|dark)\//.exec(path);
          if (match) {
            theme = match[1]!;
            path = path.slice(match[0].length);
          }
          const file = normalize(join(base, path.startsWith(DESIGN_PREFIX) ? path.slice(DESIGN_PREFIX.length) : "\0"));
          if (!file.startsWith(base + sep)) {
            res.statusCode = 403;
            res.end("Design asset is outside .lmbrain-lite/design");
            return;
          }
          try {
            const type = TYPES[extname(file).toLowerCase()] ?? "application/octet-stream";
            let body: Buffer | string = await readFile(file);
            if (theme && type.startsWith("text/html")) body = forceHtml(body.toString("utf8"), theme);
            else if (theme && type.startsWith("text/css")) body = forceScheme(body.toString("utf8"), theme);
            res.setHeader("Content-Type", type);
            res.end(body);
          } catch {
            res.statusCode = 404;
            res.end("Design asset does not exist");
          }
        })();
      });
    },
  };
}
