import { useEffect, useRef, useState } from "react";
import type { Note } from "../../types";
import { Modal } from "../Shared/Modal";

export function AgentNote({ note }: { note: Note }) {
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
        <div ref={preview} className="lt-note-preview">{note.text}</div>
        <div className="lt-note-meta">{metadata}</div>
        {truncated && (
          <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setExpanded(true)}>
            Read full note
          </button>
        )}
      </div>
      <Modal isOpen={expanded && truncated} onClose={() => setExpanded(false)} title="Agent note" subtitle={metadata}>
        <div className="lt-note-full">{note.text}</div>
      </Modal>
    </>
  );
}
