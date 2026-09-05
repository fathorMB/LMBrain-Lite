import { useEffect, useRef, useState } from "react";
import type { Note } from "../../types";
import { useWorkspace } from "../../hooks/useWorkspace";
import { useAsyncResource } from "../../hooks/useAsyncResource";
import { getWikiTree, getWikiPage } from "../../lib/commands";
import { resolveWikilink } from "../../lib/wikilinks";
import { MarkdownRenderer } from "../../lib/markdown";
import { Modal } from "../Shared/Modal";

export function AgentNote({ note }: { note: Note }) {
  const { state, setWikiPage, navigateTo, showToast } = useWorkspace();
  const { data: tree } = useAsyncResource(getWikiTree, [state.currentWorkspace?.path, note.text], { enabled: note.text.includes("[[") });
  const resolvedTargets = new Set<string>();
  for (const match of note.text.matchAll(/\[\[([^\]|]+)(?:\|[^\]]+)?\]\]/g)) {
    const target = (match[1] ?? "").trim();
    if (resolveWikilink(target, tree?.root ?? null)) resolvedTargets.add(target.toLowerCase());
  }
  const openWikilink = async (target: string) => {
    const path = resolveWikilink(target, tree?.root ?? null);
    if (!path) return;
    try {
      const page = await getWikiPage(state.currentWorkspace ? `${state.currentWorkspace.path}/${path}` : path);
      setWikiPage(page);
      setExpanded(false);
      navigateTo("wiki");
    } catch {
      showToast("Could not open the linked note.");
    }
  };
  const markdown = { content: note.text, resolvedTargets, onWikilinkClick: (target: string) => void openWikilink(target) };
  const preview = useRef<HTMLDivElement>(null);
  const [truncated, setTruncated] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const metadata = `by ${note.by ?? "agent"}${note.updated ? ` · ${note.updated}` : ""}`;

  useEffect(() => {
    const element = preview.current;
    if (!element) return;
    const measure = () => setTruncated(element.scrollHeight > element.clientHeight + 1);
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    const frame = requestAnimationFrame(measure);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  }, [note.text]);

  return (
    <>
      <div className="lt-note">
        <div ref={preview} className="lt-note-preview"><MarkdownRenderer {...markdown} inline /></div>
        <div className="lt-note-meta">{metadata}</div>
        {truncated && (
          <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setExpanded(true)}>
            Read full note
          </button>
        )}
      </div>
      <Modal isOpen={expanded && truncated} onClose={() => setExpanded(false)} title="Agent note" subtitle={metadata}>
        <MarkdownRenderer {...markdown} className="lt-note-markdown" />
      </Modal>
    </>
  );
}
