import "./DreamsView.css";
import { Icon } from "../Shared/Icon";
import { useCallback, useState } from "react";
import type { Dream } from "../../types";
import { useWorkspace } from "../../hooks/useWorkspace";
import { useFilteredList } from "../../hooks/useFilteredList";
import { useDialog } from "../../hooks/useDialog";
import { MarkdownRenderer } from "../../lib/markdown";
import { RefreshButton } from "../RefreshButton";
import { ArtifactListView } from "../Shared/ArtifactListView";
import { FilterBar, FilterSelect } from "../Shared/FilterBar";
import { ModalCloseButton } from "../Layout/ModalCloseButton";

export function DreamsView() {
  const { state, refreshWorkspaceData } = useWorkspace();
  const [status, setStatus] = useState("all");
  const [classification, setClassification] = useState("all");
  const [area, setArea] = useState("all");
  const [confidence, setConfidence] = useState("all");
  const [selected, setSelected] = useState<Dream | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const closeSelected = useCallback(() => setSelected(null), []);
  const dreams = useFilteredList(state.dreams, {
    filters: [
      (dream) => status === "all" || dream.status === status,
      (dream) => classification === "all" || dream.classification === classification,
      (dream) => area === "all" || dream.area === area,
      (dream) => confidence === "all" || dream.confidence === confidence,
    ],
  });
  const options = (values: string[]) => [...new Set(values.filter(Boolean))].sort();
  const refresh = async () => {
    setLoading(true);
    setError(null);
    try {
      await refreshWorkspaceData();
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Dream Journal could not be refreshed.");
    } finally {
      setLoading(false);
    }
  };

  return <>
    <ArtifactListView
      title="Dream Journal"
      description="Tentative, grounded technical and design debt captured during explicitly invited Project Lead dreaming sessions."
      headerActions={<RefreshButton onClick={refresh} loading={loading} />}
      summary={<>
        <div className="lt-dreams-view-read-only-notice">
          <Icon name="visibility" />
          <span>Read-only. Dreams never enter delivery automatically; promotion is always an explicit governed action.</span>
        </div>
      </>}
      filterBar={<FilterBar ariaLabel="Dream filters">
        <FilterSelect label="State" ariaLabel="Dream state" value={status} allLabel="All" onChange={setStatus} options={options(state.dreams.map((dream) => dream.status))} />
        <FilterSelect label="Kind" ariaLabel="Dream kind" value={classification} allLabel="All" onChange={setClassification} options={options(state.dreams.map((dream) => dream.classification))} />
        <FilterSelect label="Area" ariaLabel="Dream area" value={area} allLabel="All" onChange={setArea} options={options(state.dreams.map((dream) => dream.area ?? ""))} />
        <FilterSelect label="Confidence" ariaLabel="Dream confidence" value={confidence} allLabel="All" onChange={setConfidence} options={options(state.dreams.map((dream) => dream.confidence))} />
      </FilterBar>}
      items={dreams}
      totalCount={state.dreams.length}
      loading={loading}
      loadingMessage="Loading Dream Journal…"
      error={error}
      emptyAllMessage="No dreams captured yet. An explicitly invited dreaming session may produce zero or more grounded records."
      emptyFilteredMessage="No dreams match these filters."
      minColumnWidth={320}
      renderItem={(dream) => <button
        key={dream.path}
        type="button"
        aria-label={`Open ${dream.id}: ${dream.title}`}
        onClick={() => setSelected(dream)}
        className="lt-dreams-view-dream-card"
      >
        <div className="lt-dreams-view-card-heading">
          <div className="lt-dreams-view-1">
            <span className="lt-dreams-view-id-style">{dream.id}</span>
            <h2 className="lt-dreams-view-card-title">{dream.title}</h2>
          </div>
          <Icon name="chevron_right" className="lt-dreams-view-2"  />
        </div>
        <div className="lt-dreams-view-chips">
          <Chip text={dream.malformed ? "malformed" : dream.status} />
          <Chip text={dream.classification} />
          {dream.area && <Chip text={dream.area} />}
          <Chip text={`${dream.confidence} confidence`} />
        </div>
        <p className="lt-dreams-view-preview">{plainPreview(dream.body)}</p>
        <span className="lt-dreams-view-open-hint">Open full record</span>
      </button>}
    />
    {selected && <DreamDetail dream={selected} onClose={closeSelected} />}
  </>;
}

function DreamDetail({ dream, onClose }: { dream: Dream; onClose: () => void }) {
  const { dialogRef, handleKeyDown } = useDialog<HTMLDivElement>({ isOpen: true, onClose });
  const prompt = `Review ${dream.path} and explicitly choose whether to triage, promote, or discard ${dream.id}.`;
  return <div role="presentation" className="lt-dreams-view-backdrop"  onKeyDown={handleKeyDown} onMouseDown={(event) => { if (event.target === event.currentTarget) onClose(); }}>
    {/* eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
    <div ref={dialogRef} tabIndex={-1} role="dialog" aria-modal="true" aria-labelledby="dream-detail-title" className="lt-dreams-view-dialog"  onMouseDown={(event) => event.stopPropagation()}>
      <header className="lt-dreams-view-card-heading">
        <div className="lt-dreams-view-1"><span className="lt-dreams-view-id-style">{dream.id}</span><h2 id="dream-detail-title" className="lt-dreams-view-dialog-title">{dream.title}</h2></div>
        <ModalCloseButton label="Close dream detail" onClick={onClose} />
      </header>
      <div className="lt-dreams-view-chips">
        <Chip text={dream.malformed ? "malformed" : dream.status} />
        <Chip text={dream.classification} />
        {dream.area && <Chip text={dream.area} />}
        <Chip text={`${dream.confidence} confidence`} />
      </div>
      <section aria-label="Dream content" className="lt-dreams-view-markdown-panel">
        <MarkdownRenderer content={dream.body || "_No readable rationale._"} />
      </section>
      <details className="lt-dreams-view-metadata-panel">
        <summary className="lt-dreams-view-summary">Provenance and suggested disposition</summary>
        <dl className="lt-dreams-view-metadata-grid">
          <dt>Context digest</dt><dd><code>{dream.context_digest || "unavailable"}</code></dd>
          <dt>Related artifacts</dt><dd>{dream.related_artifacts.join(", ") || "none"}</dd>
          <dt>Captured</dt><dd>{dream.created || "unknown"}</dd>
          <dt>Updated</dt><dd>{dream.updated || "unknown"}</dd>
        </dl>
        <button type="button" className="lt-dreams-view-secondary-button"  onClick={() => void navigator.clipboard?.writeText(prompt)}>Copy governed action prompt</button>
      </details>
    </div>
  </div>;
}

function Chip({ text }: { text: string }) { return <span className="lt-dreams-view-chip">{text}</span>; }
function plainPreview(markdown: string) {
  const text = markdown.replace(/```[\s\S]*?```/g, " ").replace(/[^\w\s:/.()-]/g, " ").replace(/\s+/g, " ").trim();
  if (!text) return "No readable rationale.";
  return text.length > 180 ? `${text.slice(0, 177).trimEnd()}…` : text;
}
