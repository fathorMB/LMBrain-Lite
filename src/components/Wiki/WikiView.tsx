import "./WikiView.css";
import { useEffect, useMemo, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getWikiPage, getWikiTree } from "../../lib/commands";
import { headingSlug } from "../../lib/headings";
import { resolveWikilink } from "../../lib/wikilinks";
import type { WikiDocument, WikiNode, WikiPage } from "../../types";
import { Icon } from "../Shared/Icon";
import { Skeleton } from "../Viz";
import { WikiLanding } from "./WikiLanding";
import { WikiReader } from "./WikiReader";
import { WikiTreeView } from "./WikiTreeView";
import { documentForPage, indexDocuments, linkHeading } from "./model";
import { useWikiOverview } from "./useWikiOverview";

/** The tree path (`.lmbrain-lite/...`) of a page path, which can be absolute. */
function treePath(pagePath: string, workspace: string | undefined): string {
  const normalized = pagePath.replace(/\\/g, "/");
  const base = workspace?.replace(/\\/g, "/");
  return base && normalized.startsWith(`${base}/`) ? normalized.slice(base.length + 1) : normalized;
}

export function WikiView() {
  const { state, setWikiTree, setWikiPage } = useWorkspace();
  const documents = useWikiOverview();
  const [currentPage, setCurrentPage] = useState<WikiPage | null>(null);
  const [anchor, setAnchor] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [query, setQuery] = useState("");
  const [syncedWikiPage, setSyncedWikiPage] = useState<WikiPage | null>(null);

  // Another page (Pulse, the command palette) can open a document through the workspace state.
  if (state.wikiPage && state.wikiPage !== syncedWikiPage) {
    setSyncedWikiPage(state.wikiPage);
    setCurrentPage(state.wikiPage);
  }

  useEffect(() => {
    getWikiTree().then(setWikiTree).catch(console.error);
  }, [setWikiTree]);

  const tree = state.wikiTree;
  const workspace = state.currentWorkspace?.path;
  const index = useMemo(() => indexDocuments(documents ?? []), [documents]);

  const resolvedTargets = useMemo(() => {
    const names = new Set<string>();
    const collect = (node: WikiNode) => {
      if (node.kind === "file") {
        names.add(node.name.replace(/\.md$/i, "").toLowerCase());
        names.add(node.path.toLowerCase());
      }
      node.children.forEach(collect);
    };
    if (tree) collect(tree.root);
    return names;
  }, [tree]);

  const openPath = async (path: string, heading: string | null = null) => {
    setLoading(true);
    try {
      const page = await getWikiPage(workspace ? `${workspace}/${path}` : path);
      setCurrentPage(page);
      setAnchor(heading ? headingSlug(heading) : null);
      setWikiPage(page);
    } catch (err) {
      console.error("Failed to load wiki page:", err);
    } finally {
      setLoading(false);
    }
  };

  const navigate = (target: string) => {
    const page = target.split("#")[0] ?? target;
    const resolved = tree ? resolveWikilink(page, tree.root) : null;
    if (resolved) void openPath(resolved, linkHeading(target));
  };

  const openDocument = (document: WikiDocument) => void openPath(document.path);
  const current = currentPage ? treePath(currentPage.path, workspace) : null;
  const document = currentPage ? documentForPage(index, currentPage.path) : null;

  return (
    <div className="lt-wiki">
      <aside className="lt-wiki-side" aria-label="Documents">
        <div className="lt-wiki-side-head">
          <button
            type="button"
            className={`lt-wiki-home${currentPage ? "" : " lt-wiki-home--current"}`}
            onClick={() => {
              setCurrentPage(null);
              setWikiPage(null);
            }}
          >
            <Icon name="wiki" size={14} />
            Wiki home
          </button>
        </div>
        {tree ? (
          <WikiTreeView root={tree.root} query={query} onQuery={setQuery} current={current} documents={index.byPath} onOpen={(node) => void openPath(node.path)} />
        ) : (
          <div className="lt-wtree">
            <Skeleton lines={6} label="Loading the documents" />
          </div>
        )}
      </aside>

      <main className="lt-wiki-main">
        {loading && !currentPage ? (
          <div className="lt-wlanding">
            <Skeleton lines={8} label="Loading the document" />
          </div>
        ) : currentPage ? (
          <WikiReader
            page={currentPage}
            document={document}
            index={index}
            resolvedTargets={resolvedTargets}
            anchor={anchor}
            onNavigate={navigate}
            onOpenDocument={openDocument}
          />
        ) : (
          <WikiLanding documents={documents} onOpen={openDocument} />
        )}
      </main>
    </div>
  );
}
