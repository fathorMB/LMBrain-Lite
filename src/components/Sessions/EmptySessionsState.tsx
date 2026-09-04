import { Icon } from "../Shared/Icon";

export interface EmptySessionsStateProps {
  active: boolean;
  onCreate: () => void;
}

export function EmptySessionsState({ active, onCreate }: EmptySessionsStateProps) {
  if (!active) return null;
  return (
    <div className="lt-term-empty">
      <div className="lt-glyph">
        <Icon name="sessions" size={24} />
      </div>
      <div style={{ fontSize: 20, fontWeight: 800, letterSpacing: "-0.02em" }}>No sessions yet</div>
      <div className="lt-muted" style={{ marginTop: 8, fontSize: 13, lineHeight: 1.6 }}>
        Start Claude Code, Codex, or Pi in a terminal here. The <code>lite_*</code> tools are already registered for this repository.
      </div>
      <button type="button" className="lt-btn lt-btn--primary" style={{ marginTop: 18 }} onClick={onCreate}>
        <Icon name="plus" size={14} />
        Start your first session
      </button>
    </div>
  );
}
