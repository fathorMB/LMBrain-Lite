import "./FeedbackView.css";
import { useMemo, useState } from "react";
import { getKitFeedback, saveTextFile } from "../../lib/commands";
import type { KitFeedbackReport } from "../../types";
import { useAsyncResource } from "../../hooks/useAsyncResource";
import { RefreshButton } from "../RefreshButton";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile, Skeleton } from "../Viz";
import { NoteCard, SeverityMatrix, VersionTimeline } from "./FeedbackParts";
import {
  CATEGORIES,
  SEVERITIES,
  compareVersions,
  countBy,
  exportFilename,
  feedbackExportContent,
  isSerious,
  matchesFilter,
  matrix,
  resolutionOf,
  sortNotes,
  stateOf,
  statusOf,
  versionTimeline,
  type MatrixCell,
} from "./model";

async function saveFeedbackExport(report: KitFeedbackReport, version: string | null): Promise<boolean> {
  const { save } = await import("@tauri-apps/plugin-dialog");
  const path = await save({
    defaultPath: exportFilename(version),
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  if (!path) return false;
  await saveTextFile(path, feedbackExportContent(report, version));
  return true;
}

const ordered = (values: Iterable<string>, known: readonly string[]) =>
  [...values].sort((a, b) => {
    const ia = known.indexOf(a);
    const ib = known.indexOf(b);
    return (ia < 0 ? known.length : ia) - (ib < 0 ? known.length : ib) || a.localeCompare(b);
  });

/** Kit Feedback (#45): the problems of LMBrain Lite that the lead recorded. Read-only. */
export function FeedbackView() {
  const { data: report, loading, error: fetchError, refresh: fetchFeedback } = useAsyncResource(getKitFeedback);
  const [exportError, setExportError] = useState<string | null>(null);
  const [exportOpen, setExportOpen] = useState(false);
  const [severities, setSeverities] = useState<string[]>([]);
  const [categories, setCategories] = useState<string[]>([]);
  const [versions, setVersions] = useState<string[]>([]);
  const [state, setState] = useState<string>(CHIP_ALL);
  const [query, setQuery] = useState("");

  const error = exportError || fetchError;
  const notes = useMemo(() => report?.notes ?? [], [report]);
  const statuses = useMemo(() => report?.note_statuses ?? [], [report]);
  const shown = useMemo(
    () => sortNotes(notes.filter((note) => matchesFilter(note, statuses, { severities, categories, versions, state, query })), statuses),
    [notes, statuses, severities, categories, versions, state, query],
  );
  const allVersions = [...new Set(notes.map((note) => note.lmbrain_version).filter(Boolean))].sort((a, b) => compareVersions(b, a));

  const handleExport = async (selectedVersion: string | null) => {
    if (!report) return;
    setExportError(null);
    try {
      await saveFeedbackExport(report, selectedVersion);
      setExportOpen(false);
    } catch (reason) {
      setExportError(`Unable to export feedback: ${reason instanceof Error ? reason.message : String(reason)}`);
    }
  };

  const toggle = (values: string[], value: string) => (values.includes(value) ? values.filter((item) => item !== value) : [...values, value]);
  const pickCell = (cell: MatrixCell | null) => {
    setSeverities(cell ? [cell.severity] : []);
    setCategories(cell ? [cell.category] : []);
  };
  const selectedCell = severities.length === 1 && categories.length === 1 ? { severity: severities[0]!, category: categories[0]! } : null;

  const header = (
    <header className="lt-fb-head">
      <div className="lt-fb-notice">
        <Icon name="visibility" size={14} />
        <span>Read-only. The lead records a note each time LMBrain Lite does not work as its documents say. Export the notes to send them to the LMBrain Lite team.</span>
      </div>
      <div className="lt-fb-actions" role="group" aria-label="Kit Feedback actions">
        {report && report.total > 0 && (
          <button type="button" className="lt-btn lt-btn--primary" aria-expanded={exportOpen} aria-controls="feedback-export-options" onClick={() => setExportOpen((open) => !open)}>
            <Icon name="download" size={15} />
            Export feedback
          </button>
        )}
        <RefreshButton loading={loading} onClick={() => void fetchFeedback()} />
      </div>
      {exportOpen && report && (
        <section id="feedback-export-options" aria-label="Feedback export options" className="lt-fb-export">
          <span className="lt-dim">The export has all the notes. It does not use the filters of the page.</span>
          <button type="button" className="lt-btn" onClick={() => void handleExport(null)}>
            Download all items
          </button>
          {allVersions.map((item) => (
            <button key={item} type="button" className="lt-btn" onClick={() => void handleExport(item)}>
              Download v{item}
            </button>
          ))}
        </section>
      )}
    </header>
  );

  if (!report) {
    return (
      <div className="lt-fb">
        {header}
        {error ? (
          <div role="alert" className="lt-critbox">
            {error}
          </div>
        ) : (
          <Skeleton variant="block" height={120} label="Loading kit feedback" />
        )}
      </div>
    );
  }

  if (report.total === 0) {
    return (
      <div className="lt-fb">
        {header}
        {error && (
          <div role="alert" className="lt-critbox">
            {error}
          </div>
        )}
        <EmptyState
          illustration={<Icon name="feedback" size={28} />}
          title="No kit feedback yet"
          hint={
            <>
              The lead records a note with <code>lmbrain_feedback_record</code> when a tool of LMBrain Lite fails for a correct call, when a kit document is wrong or missing, or when the kit makes a step
              of the work hard. The notes show up here, with the evidence, and you can export them for the LMBrain Lite team.
            </>
          }
        />
      </div>
    );
  }

  const open = notes.filter((note) => stateOf(note, statuses) === "open");
  const serious = open.filter((note) => isSerious(note.severity)).length;
  const affected = new Set(open.map((note) => note.lmbrain_version).filter(Boolean)).size;
  const grid = matrix(notes);
  const timeline = versionTimeline(report);
  const severityCounts = countBy(notes.map((note) => note.severity));
  const categoryCounts = countBy(notes.map((note) => note.category));
  const versionCounts = countBy(notes.map((note) => note.lmbrain_version));

  return (
    <div className="lt-fb">
      {header}
      {error && (
        <div role="alert" className="lt-critbox">
          {error}
        </div>
      )}

      <div className="lt-fb-kpis lt-stagger">
        <KpiTile label="Open" value={open.length} color={open.length ? "var(--warn)" : "var(--good)"} hint={`of ${report.total} notes`} />
        <KpiTile label="Resolved" value={notes.length - open.length} color="var(--good)" hint="closed against a release" />
        <KpiTile label="High severity" value={serious} color={serious ? "var(--crit)" : "var(--good)"} hint="open, blocking or high" />
        <KpiTile label="Versions affected" value={affected} color="var(--violet)" hint="with open notes" />
      </div>

      <div className="lt-fb-grid">
        <section className="lt-fb-card" aria-label="Severity by category">
          <div className="lt-fb-label">Severity × category</div>
          <SeverityMatrix {...grid} selected={selectedCell} onSelect={pickCell} />
        </section>
        <section className="lt-fb-card" aria-label="By version">
          <div className="lt-fb-label">By version</div>
          <VersionTimeline points={timeline} selected={versions} onSelect={(version) => setVersions((current) => toggle(current, version))} />
        </section>
      </div>

      <div className="lt-fb-filters">
        <label className="lt-fb-search">
          <Icon name="search" size={13} />
          <input type="search" value={query} placeholder="Search notes…" aria-label="Search feedback" onChange={(event) => setQuery(event.target.value)} />
        </label>
        <ChipFilter label="State" value={state} onChange={setState} allLabel="All" allCount={notes.length} options={[{ value: "open", count: open.length }, { value: "resolved", count: notes.length - open.length }]} />
        <ChipFilter label="Severity" multiple value={severities} onChange={setSeverities} options={ordered(severityCounts.keys(), SEVERITIES).map((value) => ({ value, count: severityCounts.get(value) }))} />
        <ChipFilter label="Category" multiple value={categories} onChange={setCategories} options={ordered(categoryCounts.keys(), CATEGORIES).map((value) => ({ value, count: categoryCounts.get(value) }))} />
        <ChipFilter label="Version" multiple value={versions} onChange={setVersions} options={allVersions.map((value) => ({ value, label: `v${value}`, count: versionCounts.get(value) }))} />
      </div>

      {shown.length === 0 ? (
        <EmptyState compact title="No feedback matches these filters" hint="Clear a chip or a cell of the matrix to see more." />
      ) : (
        <div className="lt-fb-notes lt-stagger">
          {shown.map((note, index) => (
            <NoteCard key={note.id} note={note} index={index} status={statusOf(note, statuses)} resolution={resolutionOf(note, report.resolutions ?? [])} />
          ))}
        </div>
      )}
    </div>
  );
}
