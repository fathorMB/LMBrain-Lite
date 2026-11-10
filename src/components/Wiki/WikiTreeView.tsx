import { useRef, useState, type KeyboardEvent } from "react";
import type { WikiDocument, WikiNode } from "../../types";
import { Icon } from "../Shared/Icon";
import { filterTree, folderIcon, recentFade, visibleRows, type TreeRow } from "./model";

export interface WikiTreeViewProps {
  root: WikiNode;
  query: string;
  onQuery: (query: string) => void;
  /** The tree path of the open document. */
  current: string | null;
  documents: Map<string, WikiDocument>;
  onOpen: (node: WikiNode) => void;
}

/**
 * The documents of the kit as a tree. The search filters it as the operator
 * types. Keyboard: Up and Down move, Right opens a folder or goes in, Left
 * closes it or goes to the parent, Enter opens, Home and End jump.
 */
export function WikiTreeView({ root, query, onQuery, current, documents, onOpen }: WikiTreeViewProps) {
  // The root is open; the folders under it start closed.
  const [open, setOpen] = useState<Set<string>>(() => new Set());
  // The folders of the open document open by themselves, unless the operator closed them.
  const [closed, setClosed] = useState<Set<string>>(() => new Set());
  const [focus, setFocus] = useState<string | null>(null);
  const rowRefs = useRef(new Map<string, HTMLDivElement>());

  const filtered = filterTree(root, query);
  const searching = query.trim().length > 0;
  const isOpen = (path: string) => searching || (!closed.has(path) && (open.has(path) || (current?.startsWith(`${path}/`) ?? false)));
  const rows = filtered ? visibleRows(filtered, isOpen) : [];
  const focusPath = rows.some((row) => row.node.path === focus) ? focus : (rows.find((row) => row.node.path === current)?.node.path ?? rows[0]?.node.path ?? null);

  const toggle = (path: string, value?: boolean) => {
    const shouldOpen = value ?? !isOpen(path);
    const update = (set: Set<string>, add: boolean) => {
      const next = new Set(set);
      if (add) next.add(path);
      else next.delete(path);
      return next;
    };
    setOpen((previous) => update(previous, shouldOpen));
    setClosed((previous) => update(previous, !shouldOpen));
  };

  const moveTo = (path: string | undefined) => {
    if (!path) return;
    setFocus(path);
    rowRefs.current.get(path)?.focus();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>, row: TreeRow, index: number) => {
    const folder = row.node.kind !== "file";
    const keys: Record<string, () => void> = {
      ArrowDown: () => moveTo(rows[index + 1]?.node.path),
      ArrowUp: () => moveTo(rows[index - 1]?.node.path),
      Home: () => moveTo(rows[0]?.node.path),
      End: () => moveTo(rows[rows.length - 1]?.node.path),
      ArrowRight: () => {
        if (!folder) return;
        if (!isOpen(row.node.path)) toggle(row.node.path, true);
        else moveTo(rows[index + 1]?.parent === row.node.path ? rows[index + 1]?.node.path : undefined);
      },
      ArrowLeft: () => {
        if (folder && isOpen(row.node.path) && !searching) toggle(row.node.path, false);
        else moveTo(row.parent ?? undefined);
      },
      Enter: () => (folder ? toggle(row.node.path) : onOpen(row.node)),
      " ": () => (folder ? toggle(row.node.path) : onOpen(row.node)),
    };
    const action = keys[event.key];
    if (action) {
      event.preventDefault();
      action();
    }
  };

  return (
    <div className="lt-wtree">
      <label className="lt-wtree-search">
        <Icon name="search" size={13} />
        <input type="search" value={query} placeholder="Filter documents…" aria-label="Filter the documents" onChange={(event) => onQuery(event.target.value)} />
      </label>
      {rows.length === 0 ? (
        <div className="lt-dim lt-wtree-none">{searching ? `Nothing matches "${query.trim()}".` : "The kit has no documents yet."}</div>
      ) : (
        <div role="tree" aria-label="Documents" className="lt-wtree-list">
          {rows.map((row, index) => {
            const { node } = row;
            const folder = node.kind !== "file";
            const document = folder ? undefined : documents.get(node.path);
            const fade = recentFade(document?.modified);
            return (
              <div
                key={node.path}
                ref={(element) => {
                  if (element) rowRefs.current.set(node.path, element);
                  else rowRefs.current.delete(node.path);
                }}
                role="treeitem"
                aria-level={row.level}
                aria-expanded={folder ? isOpen(node.path) : undefined}
                aria-selected={!folder && node.path === current}
                tabIndex={node.path === focusPath ? 0 : -1}
                className={["lt-wtree-row", folder ? "lt-wtree-row--folder" : "", node.path === current ? "lt-wtree-row--current" : ""].filter(Boolean).join(" ")}
                style={{ paddingLeft: 8 + (row.level - 1) * 16 }}
                onClick={() => {
                  setFocus(node.path);
                  if (folder) toggle(node.path);
                  else onOpen(node);
                }}
                onKeyDown={(event) => onKeyDown(event, row, index)}
              >
                {folder ? (
                  <span className="lt-wtree-chev" aria-hidden="true">
                    <Icon name={isOpen(node.path) ? "down" : "right"} size={12} />
                  </span>
                ) : (
                  <span className="lt-wtree-chev" aria-hidden="true" />
                )}
                <Icon name={folder ? folderIcon(node.kind) : "article"} size={folder ? 15 : 14} className="lt-wtree-icon" />
                <span className="lt-wtree-name">{node.name}</span>
                {fade > 0 && <span className="lt-wtree-recent" style={{ opacity: Math.max(fade, 0.2) }} title="Changed in the last day" aria-label="changed in the last day" />}
                {folder && node.count !== null && <span className="lt-wtree-count">{node.count}</span>}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
