import type { KitFeedbackNote, KitFeedbackNoteStatus, KitFeedbackResolution } from "../../types";
import { Icon } from "../Shared/Icon";
import { TooltipRows, useTooltip } from "../Viz";
import { severityColor, type MatrixCell, type VersionPoint } from "./model";

// ─── Severity × category matrix ──────────────────────────────────

function Cell({ cell, max, selected, onSelect }: { cell: MatrixCell; max: number; selected: boolean; onSelect: () => void }) {
  const tooltip = useTooltip(cell.count ? <TooltipRows title={`${cell.severity} · ${cell.category}`} rows={[["Notes", String(cell.count)]]} note="Click to filter the notes." /> : null);
  if (cell.count === 0) return <span className="lt-fb-cell lt-fb-cell--empty" aria-hidden="true" />;
  // The area of the square follows the count.
  const size = 30 + 70 * Math.sqrt(cell.count / max);
  return (
    <button
      type="button"
      className={`lt-fb-cell${selected ? " lt-fb-cell--selected" : ""}`}
      style={{ ["--sev" as string]: severityColor(cell.severity), ["--size" as string]: `${size}%`, ["--alpha" as string]: 0.25 + 0.6 * (cell.count / max) }}
      aria-label={`${cell.severity} ${cell.category}: ${cell.count} ${cell.count === 1 ? "note" : "notes"}`}
      aria-pressed={selected}
      onClick={onSelect}
      {...tooltip}
    >
      <span className="lt-fb-cell-box" />
      <span className="lt-fb-cell-n">{cell.count}</span>
    </button>
  );
}

export interface MatrixProps {
  severities: string[];
  categories: string[];
  cells: MatrixCell[];
  max: number;
  selected: { severity: string; category: string } | null;
  onSelect: (cell: MatrixCell | null) => void;
}

/** Severity in rows, category in columns. The size and the strength of a cell are its count. */
export function SeverityMatrix({ severities, categories, cells, max, selected, onSelect }: MatrixProps) {
  const total = cells.reduce((all, cell) => all + cell.count, 0);
  const busiest = cells.reduce<MatrixCell | null>((best, cell) => (!best || cell.count > best.count ? cell : best), null);
  return (
    <div
      className="lt-fb-matrix"
      role="group"
      aria-label={`Severity by category: ${total} notes${busiest && busiest.count ? `, most in ${busiest.severity} ${busiest.category} with ${busiest.count}` : ""}`}
      style={{ gridTemplateColumns: `86px repeat(${categories.length}, minmax(52px, 1fr))` }}
    >
      <span />
      {categories.map((category) => (
        <span key={category} className="lt-fb-matrix-col">
          {category}
        </span>
      ))}
      {severities.map((severity) => (
        <div key={severity} className="lt-fb-matrix-row" style={{ display: "contents" }}>
          <span className="lt-fb-matrix-sev" style={{ ["--sev" as string]: severityColor(severity) }}>
            {severity}
          </span>
          {categories.map((category) => {
            const cell = cells.find((item) => item.severity === severity && item.category === category)!;
            const on = selected?.severity === severity && selected.category === category;
            return <Cell key={category} cell={cell} max={max} selected={on} onSelect={() => onSelect(on ? null : cell)} />;
          })}
        </div>
      ))}
    </div>
  );
}

// ─── Version timeline ────────────────────────────────────────────

function VersionColumn({ point, max, selected, onSelect }: { point: VersionPoint; max: number; selected: boolean; onSelect: () => void }) {
  const tooltip = useTooltip(
    <TooltipRows
      title={`v${point.version}`}
      rows={[
        ["Found, still open", String(point.open)],
        ["Found, resolved later", String(point.resolved)],
        ["Resolved in this version", String(point.fixed)],
      ]}
    />,
  );
  const found = point.open + point.resolved;
  return (
    <button
      type="button"
      className={`lt-fb-ver${selected ? " lt-fb-ver--selected" : ""}`}
      aria-pressed={selected}
      aria-label={`v${point.version}: ${found} found (${point.open} open), ${point.fixed} resolved in this version`}
      onClick={onSelect}
      {...tooltip}
    >
      <span className="lt-fb-ver-bars" aria-hidden="true">
        <span className="lt-fb-ver-stack" style={{ height: `${(found / max) * 100}%` }}>
          <span className="lt-fb-ver-open" style={{ flexGrow: point.open }} />
          <span className="lt-fb-ver-resolved" style={{ flexGrow: point.resolved }} />
        </span>
        <span className="lt-fb-ver-fixed" style={{ height: `${(point.fixed / max) * 100}%` }} />
      </span>
      <span className="lt-fb-ver-label">v{point.version}</span>
    </button>
  );
}

/** For each version: the notes found in it (open and resolved later) and the notes that it resolved. */
export function VersionTimeline({ points, selected, onSelect }: { points: VersionPoint[]; selected: string[]; onSelect: (version: string) => void }) {
  const max = Math.max(1, ...points.map((point) => Math.max(point.open + point.resolved, point.fixed)));
  const found = points.reduce((all, point) => all + point.open + point.resolved, 0);
  const fixed = points.reduce((all, point) => all + point.fixed, 0);
  return (
    <div className="lt-fb-timeline" role="group" aria-label={`Notes by LMBrain version: ${found} found over ${points.length} versions, ${fixed} resolved`}>
      <div className="lt-fb-timeline-cols">
        {points.map((point) => (
          <VersionColumn key={point.version} point={point} max={max} selected={selected.includes(point.version)} onSelect={() => onSelect(point.version)} />
        ))}
      </div>
      <ul className="lt-legend" aria-hidden="true">
        <li>
          <i style={{ background: "var(--warn)" }} />
          found, open
        </li>
        <li>
          <i style={{ background: "var(--dim)" }} />
          found, resolved later
        </li>
        <li>
          <i style={{ background: "var(--good)" }} />
          resolved in the version
        </li>
      </ul>
    </div>
  );
}

// ─── Note card ───────────────────────────────────────────────────

export function NoteCard({ note, status, resolution, index }: { note: KitFeedbackNote; status: KitFeedbackNoteStatus | null; resolution: KitFeedbackResolution | null; index: number }) {
  const resolved = status?.status === "resolved";
  const reconfirmed = status?.reconfirmed_in ?? [];
  const extras: Array<[string, string, string | null]> = [
    ["evidence", "Evidence", note.evidence],
    ["workaround", "Workaround", note.workaround],
    ["improvement", "Suggested improvement", note.suggested_improvement],
  ];
  return (
    <article className={`lt-fb-note${resolved ? " lt-fb-note--resolved" : ""}`} style={{ ["--sev" as string]: severityColor(note.severity), ["--i" as string]: index }} aria-label={`${note.id}: ${note.summary}`}>
      <header className="lt-fb-note-head">
        <span className="lt-mono lt-fb-note-id">{note.id}</span>
        <span className="lt-fb-sev">{note.severity}</span>
        <span className="lt-fb-tag">{note.category}</span>
        <span className="lt-fb-tag lt-mono">v{note.lmbrain_version}</span>
        <span className={`lt-fb-state lt-fb-state--${resolved ? "resolved" : "open"}`}>{resolved ? "resolved" : "open"}</span>
      </header>
      <h3 className="lt-fb-note-title">{note.summary}</h3>

      {resolved && (
        <div className="lt-fb-resolution">
          <Icon name="check_circle" size={14} />
          <span>
            Resolved in <b>v{status?.resolved_in ?? resolution?.version ?? "?"}</b>
            {resolution?.reference ? ` · ${resolution.reference}` : ""}
            {resolution ? ` · by ${resolution.actor}, ${resolution.timestamp.slice(0, 10)}` : ""}
          </span>
        </div>
      )}
      {!resolved && reconfirmed.length > 0 && (
        <div className="lt-fb-reconfirmed">
          <Icon name="refresh" size={13} />
          Still there in {reconfirmed.map((version) => `v${version}`).join(", ")}
        </div>
      )}

      <div className="lt-fb-compare">
        <section aria-label="Observed">
          <div className="lt-fb-label">Observed</div>
          <p>{note.observed_behavior}</p>
        </section>
        <section aria-label="Expected">
          <div className="lt-fb-label">Expected</div>
          <p>{note.expected_behavior}</p>
        </section>
      </div>
      <p className="lt-fb-impact">
        <span className="lt-fb-label">Impact</span> {note.impact}
      </p>

      {extras
        .filter(([, , value]) => Boolean(value))
        .map(([key, label, value]) => (
          <details key={key} className="lt-fb-more">
            <summary>{label}</summary>
            <p className={key === "evidence" ? "lt-fb-evidence" : undefined}>{value}</p>
          </details>
        ))}

      <footer className="lt-fb-note-foot">
        <span>by {note.actor}</span>
        <span>{note.timestamp.slice(0, 10)}</span>
        {note.related_note && <span>related {note.related_note}</span>}
      </footer>
    </article>
  );
}
