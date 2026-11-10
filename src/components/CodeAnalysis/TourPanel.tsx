import type { ReactNode } from "react";
import { Icon } from "../Shared/Icon";
import { EmptyState } from "../Viz";
import { CHAPTERS, notesPrompt, type CodePoint } from "./model";

interface TourPanelProps {
  point: CodePoint;
  step: number;
  onStep: (step: number) => void;
  /** Copies the prompt that asks the lead for the notes. */
  onCopyPrompt: (prompt: string) => void;
}

/**
 * The text of a note with `**bold**` and `` `code` `` marks. The parser makes
 * React nodes: the text of the lead is never put in the page as HTML.
 */
function renderNoteText(text: string): ReactNode[] {
  const nodes: ReactNode[] = [];
  const pattern = /\*\*([^*]+)\*\*|`([^`]+)`/g;
  let last = 0;
  for (const match of text.matchAll(pattern)) {
    const start = match.index ?? 0;
    if (start > last) nodes.push(text.slice(last, start));
    if (match[1] !== undefined) nodes.push(<strong key={start}>{match[1]}</strong>);
    else nodes.push(<code key={start}>{match[2]}</code>);
    last = start + match[0].length;
  }
  if (last < text.length) nodes.push(text.slice(last));
  return nodes;
}

/** The guided tour: the notes that the lead wrote for the snapshot, one step at a time. */
export function TourPanel({ point, step, onStep, onCopyPrompt }: TourPanelProps) {
  const note = point.note;
  const steps = note?.steps ?? [];
  if (!note || steps.length === 0) {
    const prompt = notesPrompt(point.milestone);
    return (
      <EmptyState
        compact
        title="No guided tour for this snapshot"
        hint="The lead writes the tour: a small number of steps that show what is important in this snapshot. Copy the prompt and give it to the lead."
        action={
          <div className="lt-ca-prompt">
            <code>{prompt}</code>
            <button type="button" className="lt-btn" onClick={() => onCopyPrompt(prompt)}>
              <Icon name="content_copy" size={14} />
              Copy the prompt
            </button>
          </div>
        }
      />
    );
  }

  const current = Math.max(0, Math.min(steps.length - 1, step));
  const active = steps[current];
  if (!active) return null;
  const chapter = CHAPTERS.find((item) => item.id === active.focus.chapter)?.label ?? active.focus.chapter;

  return (
    <div className="lt-ca-tour">
      <div className="lt-ca-tour-head">
        <span className="lt-ca-tour-avatar" aria-hidden="true">
          {(note.by || "L").slice(0, 1).toUpperCase()}
        </span>
        <div>
          <div className="lt-ca-tour-by">{note.by || "lead"}</div>
          <div className="lt-ca-tour-meta">
            Step {current + 1} of {steps.length} · {chapter} · {point.label}
          </div>
        </div>
      </div>
      {/* The key starts the entry animation again for each step. */}
      <div className="lt-ca-tour-step" key={`${point.key}-${current}`} aria-live="polite">
        {active.figure && <div className="lt-ca-tour-figure">{active.figure}</div>}
        <h3 className="lt-ca-tour-title">{active.title}</h3>
        <p className="lt-ca-tour-body">{renderNoteText(active.body)}</p>
      </div>
      <div className="lt-ca-tour-nav">
        <button type="button" className="lt-btn lt-btn--ghost" disabled={current === 0} onClick={() => onStep(current - 1)}>
          Back
        </button>
        <div className="lt-ca-tour-dots">
          {steps.map((item, index) => (
            <button
              key={index}
              type="button"
              className="lt-ca-tour-dot"
              aria-current={index === current ? "step" : undefined}
              aria-label={`Step ${index + 1}: ${item.title}`}
              onClick={() => onStep(index)}
            />
          ))}
        </div>
        <button type="button" className="lt-btn lt-btn--primary" disabled={current === steps.length - 1} onClick={() => onStep(current + 1)}>
          Next insight
          <Icon name="arrow" size={13} />
        </button>
      </div>
    </div>
  );
}
