import "./FeedbackView.css";
import { Icon } from "../Shared/Icon";
import { useMemo, useState } from "react";
import { getKitFeedback, saveTextFile } from "../../lib/commands";
import type { KitFeedbackReport, KitFeedbackNote, KitFeedbackNoteStatus } from "../../types";
import { useAsyncResource } from "../../hooks/useAsyncResource";
import { RefreshButton } from "../RefreshButton";
import { CardGrid, PageHeader, PageShell } from "../Shared/PageLayout";
import { FilterBar, FilterSelect, FilterSearchInput } from "../Shared/FilterBar";

const severityRank: Record<string, number> = {
  blocking: 5, critical: 4, high: 3, medium: 2, low: 1, info: 0,
};

function exportFilename(version: string | null): string {
  const scope = version ? `v${version.replace(/[^a-zA-Z0-9._-]+/g, "_")}` : "all";
  return `lmbrain-kit-feedback-${scope}.json`;
}

function feedbackExportContent(report: KitFeedbackReport, version: string | null): string {
  const notes = version === null
    ? report.notes
    : report.notes.filter((note) => note.lmbrain_version === version);
  const exportedIds = new Set(notes.map((note) => note.id));
  return JSON.stringify({
    schema_version: "1",
    source_report: report.path,
    scope: version === null ? "all" : "version",
    lmbrain_version: version,
    notes,
    resolutions: (report.resolutions ?? []).filter((event) => exportedIds.has(event.note_id)),
    note_statuses: (report.note_statuses ?? []).filter((status) => exportedIds.has(status.note_id)),
  }, null, 2);
}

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

export function FeedbackView() {
  const { data: report, loading, error: fetchError, refresh: fetchFeedback } = useAsyncResource(getKitFeedback);
  const [exportError, setExportError] = useState<string | null>(null);
  const [severity, setSeverity] = useState("all");
  const [category, setCategory] = useState("all");
  const [version, setVersion] = useState("all");
  const [exportOpen, setExportOpen] = useState(false);
  const [query, setQuery] = useState("");

  const error = exportError || fetchError;

  const filteredNotes = useMemo(() => {
    if (!report) return [];
    return report.notes.filter((note) => {
      const text = [
        note.id, note.summary, note.observed_behavior, note.expected_behavior,
        note.impact, note.workaround, note.suggested_improvement, note.actor
      ].filter(Boolean).join(" ").toLowerCase();

      return (severity === "all" || note.severity === severity)
        && (category === "all" || note.category === category)
        && (version === "all" || note.lmbrain_version === version)
        && text.includes(query.trim().toLowerCase());
    }).sort((left, right) => {
      return (severityRank[right.severity] ?? 0) - (severityRank[left.severity] ?? 0)
        || right.timestamp.localeCompare(left.timestamp);
    });
  }, [report, severity, category, version, query]);

  const categories = Object.keys(report?.counts_by_category ?? {}).sort();
  const severities = Object.keys(report?.counts_by_severity ?? {}).sort((a, b) =>
    (severityRank[b] ?? 0) - (severityRank[a] ?? 0)
  );
  const versions = [...new Set((report?.notes ?? []).map((note) => note.lmbrain_version).filter(Boolean))]
    .sort((left, right) => right.localeCompare(left, undefined, { numeric: true, sensitivity: "base" }));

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

  return (
    <PageShell archetype="dense">
      <PageHeader
        title="Kit Feedback"
        description="Evidence-backed observations about LMBrain Lite itself. This view is read-only."
        actions={<RefreshButton loading={loading} onClick={() => { void fetchFeedback(); }} />}
      />

      {error && <div role="alert" className="lt-feedback-view-error-style">{error}</div>}
      {loading && !report && <p role="status" className="lt-feedback-view-muted">Loading kit feedback…</p>}

      {!loading && report && report.total === 0 && (
        <div className="lt-empty lt-feedback-view-empty">No kit feedback notes found.</div>
      )}

      {report && report.total > 0 && (
        <>
          <div className="lt-feedback-view-1">
            <button
              type="button"
              aria-expanded={exportOpen}
              aria-controls="feedback-export-options"
              onClick={() => setExportOpen((open) => !open)}
              className="lt-btn lt-feedback-view-export-button"
            >
              <Icon name="download" size={17} />
              Export feedback
            </button>
          </div>
          {exportOpen && (
            <section id="feedback-export-options" aria-label="Feedback export options" className="lt-feedback-view-export-options">
              <span className="lt-feedback-view-muted">Exports use all loaded notes and ignore the current view filters.</span>
              <button type="button" onClick={() => void handleExport(null)} className="lt-btn lt-feedback-view-export-option-button">
                Download all items
              </button>
              {versions.map((item) => (
                <button key={item} type="button" onClick={() => void handleExport(item)} className="lt-btn lt-feedback-view-export-option-button">
                  Download v{item}
                </button>
              ))}
            </section>
          )}

          <section aria-label="Feedback summary" className="lt-feedback-view-summary-grid">
            <div className="lt-card lt-card--flat lt-feedback-view-card">
              <div className="lt-feedback-view-summary-value">{report.total}</div>
              <div className="lt-feedback-view-muted">Total</div>
            </div>
            {Object.entries(report.counts_by_severity).sort((a, b) => (severityRank[b[0]] ?? 0) - (severityRank[a[0]] ?? 0)).map(([label, count]) => (
              <div key={`sev-${label}`} className="lt-card lt-card--flat lt-feedback-view-card">
                <div className="lt-feedback-view-summary-value">{count}</div>
                <div className="lt-feedback-view-muted">{label} (severity)</div>
              </div>
            ))}
            {Object.entries(report.counts_by_category).map(([label, count]) => (
              <div key={`cat-${label}`} className="lt-card lt-card--flat lt-feedback-view-card">
                <div className="lt-feedback-view-summary-value">{count}</div>
                <div className="lt-feedback-view-muted">{label}</div>
              </div>
            ))}
          </section>

          <FilterBar ariaLabel="Feedback filters">
            <FilterSelect
              label="Version"
              ariaLabel="Feedback version"
              value={version}
              allLabel="All versions"
              onChange={setVersion}
              options={versions.map((item) => ({ value: item, label: `v${item}` }))}
            />
            <FilterSelect
              label="Severity"
              ariaLabel="Feedback severity"
              value={severity}
              allLabel="All"
              onChange={setSeverity}
              options={severities}
            />
            <FilterSelect
              label="Category"
              ariaLabel="Feedback category"
              value={category}
              allLabel="All"
              onChange={setCategory}
              options={categories}
            />
            <FilterSearchInput
              label="Search"
              ariaLabel="Search feedback"
              value={query}
              onChange={setQuery}
              placeholder="Search notes…"
            />
          </FilterBar>

          {filteredNotes.length === 0 && <div className="lt-empty lt-feedback-view-empty">No feedback matches these filters.</div>}

          {/* Notes expand into multi-paragraph prose, so they get a wider
              column minimum than the 360px default. */}
          <CardGrid minColumnWidth={420}>
            {filteredNotes.map((note) => (
              <FeedbackNoteCard
                key={note.id}
                note={note}
                status={report?.note_statuses?.find((status) => status.note_id === note.id) ?? null}
              />
            ))}
          </CardGrid>
        </>
      )}
    </PageShell>
  );
}

function FeedbackNoteCard({
  note,
  status,
}: {
  note: KitFeedbackNote;
  status: KitFeedbackNoteStatus | null;
}) {
  const [expanded, setExpanded] = useState(false);

  return (
    <div className="lt-card lt-card--flat lt-feedback-view-finding-card">
      <button
        type="button"
        onClick={() => setExpanded(!expanded)}
        className="lt-feedback-view-2"
        aria-expanded={expanded}
      >
        <div className="lt-feedback-view-3">
          <strong className="lt-feedback-view-4">{note.id}</strong>
          <span className={`lt-pill lt-pill--${["blocking", "critical", "high"].includes(note.severity) ? "crit" : note.severity === "medium" ? "warn" : note.severity === "low" ? "done" : "neutral"}`}>{note.severity}</span>
          <span className="lt-feedback-view-tag-badge-style">{note.category}</span>
          <span className="lt-feedback-view-tag-badge-style">v{note.lmbrain_version}</span>
          {status?.status === "resolved" && (
            <span className="lt-feedback-view-5">
              resolved{status.resolved_in ? ` in ${status.resolved_in}` : ""}
            </span>
          )}
          {status?.status === "open" && status.reconfirmed_in.length > 0 && (
            <span className="lt-feedback-view-6">
              reconfirmed {status.reconfirmed_in[status.reconfirmed_in.length - 1]}
            </span>
          )}
        </div>
        <div className="lt-feedback-view-7">{note.summary}</div>
      </button>

      {expanded && (
        <div className="lt-feedback-view-8">
          <div className="lt-feedback-view-9">
            <strong className="lt-feedback-view-10">Observed Behavior</strong>
            <div className="lt-feedback-view-11">{note.observed_behavior}</div>
          </div>

          <div className="lt-feedback-view-9">
            <strong className="lt-feedback-view-10">Expected Behavior</strong>
            <div className="lt-feedback-view-11">{note.expected_behavior}</div>
          </div>

          <div className="lt-feedback-view-9">
            <strong className="lt-feedback-view-10">Impact</strong>
            <div className="lt-feedback-view-11">{note.impact}</div>
          </div>

          <div className="lt-feedback-view-9">
            <strong className="lt-feedback-view-10">Evidence</strong>
            <div className="lt-feedback-view-12">{note.evidence}</div>
          </div>

          {note.workaround && (
            <div className="lt-feedback-view-9">
              <strong className="lt-feedback-view-10">Workaround</strong>
              <div className="lt-feedback-view-11">{note.workaround}</div>
            </div>
          )}

          {note.suggested_improvement && (
            <div className="lt-feedback-view-9">
              <strong className="lt-feedback-view-10">Suggested Improvement</strong>
              <div className="lt-feedback-view-11">{note.suggested_improvement}</div>
            </div>
          )}

          <div className="lt-feedback-view-13">
            <span>Actor: {note.actor}</span>
            <span>Date: {note.timestamp}</span>
            {note.related_note && <span>Related: {note.related_note}</span>}
          </div>
        </div>
      )}
    </div>
  );
}
