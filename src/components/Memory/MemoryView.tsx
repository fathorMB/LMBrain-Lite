import "./MemoryView.css";
import { useState } from "react";
import type { ProjectMemory } from "../../types";
import { useWorkspace } from "../../hooks/useWorkspace";
import { useFilteredList } from "../../hooks/useFilteredList";
import { useDialog } from "../../hooks/useDialog";
import { MarkdownRenderer } from "../../lib/markdown";
import { RefreshButton } from "../RefreshButton";
import { ArtifactListView } from "../Shared/ArtifactListView";
import { FilterBar, FilterSearchInput, FilterSelect } from "../Shared/FilterBar";
import { ModalCloseButton } from "../Layout/ModalCloseButton";
import { Icon } from "../Shared/Icon";

export function MemoryView() {
  const { state, refreshWorkspaceData } = useWorkspace();
  const [status, setStatus] = useState("all");
  const [query, setQuery] = useState("");
  const [relationship, setRelationship] = useState("all");
  const [tag, setTag] = useState("all");
  const [availability, setAvailability] = useState("all");
  const [selected, setSelected] = useState<ProjectMemory | null>(null);
  const [loading, setLoading] = useState(false); const [error, setError] = useState<string | null>(null);
  const memories = useFilteredList(state.memories, { query, getSearchText: (m) => `${m.name} ${m.summary} ${m.relevance} ${m.tags.join(" ")} ${m.remote_url ?? ""} ${m.repository_path}`, filters: [
    (m) => status === "all" || m.status === status,
    (m) => relationship === "all" || m.relationship === relationship,
    (m) => tag === "all" || m.tags.includes(tag),
    (m) => availability === "all" || (availability === "available" ? m.available : !m.available),
  ] });
  const options = (items: string[]) => [...new Set(items.filter(Boolean))].sort();
  const refresh = async () => { setLoading(true); setError(null); try { await refreshWorkspaceData(); } catch (e) { setError(e instanceof Error ? e.message : "Project Memory could not be refreshed."); } finally { setLoading(false); } };
  return <>
    <ArtifactListView title="Project Memory" description="Useful, evidence-backed facts about other repositories this project encounters." headerActions={<RefreshButton onClick={refresh} loading={loading} />}
      summary={<div className="lt-memory-notice"><Icon name="visibility" /><span>Read-only. Ask the lead to remember or update a project; external repositories are never modified.</span></div>}
      filterBar={<FilterBar ariaLabel="Project Memory filters">
        <FilterSearchInput value={query} onChange={setQuery} placeholder="Search project memory…" ariaLabel="Search Project Memory" />
        <FilterSelect label="Status" ariaLabel="Memory status" value={status} allLabel="All" onChange={setStatus} options={options(state.memories.map((m) => m.status))} />
        <FilterSelect label="Relationship" ariaLabel="Memory relationship" value={relationship} allLabel="All" onChange={setRelationship} options={options(state.memories.map((m) => m.relationship))} />
        <FilterSelect label="Tag" ariaLabel="Memory tag" value={tag} allLabel="All" onChange={setTag} options={options(state.memories.flatMap((m) => m.tags))} />
        <FilterSelect label="Local copy" ariaLabel="Local repository availability" value={availability} allLabel="All" onChange={setAvailability} options={["available", "unavailable"]} />
      </FilterBar>}
      items={memories} totalCount={state.memories.length} loading={loading} loadingMessage="Loading Project Memory…" error={error}
      emptyAllMessage="No project memories yet. Ask the lead to remember an inspected local repository when it becomes useful."
      emptyFilteredMessage="No project memories match these filters." minColumnWidth={320}
      renderItem={(memory) => <button key={memory.path} type="button" className="lt-memory-card" aria-label={`Open ${memory.id}: ${memory.name}`} onClick={() => setSelected(memory)}>
        <div className="lt-memory-heading"><span className="lt-memory-id">{memory.id}</span><h2>{memory.name}</h2><Icon name="chevron_right" /></div>
        <div className="lt-memory-chips"><Chip text={memory.malformed ? "malformed" : memory.status} /><Chip text={memory.relationship} /><Chip text={memory.available ? "local copy available" : "local copy unavailable"} />{memory.tags.map((value) => <Chip key={value} text={value} />)}</div>
        <p>{memory.summary || "No readable summary."}</p><p className="lt-memory-relevance">{memory.relevance}</p>
        <footer>Last seen {memory.last_seen || "unknown"} · {memory.encounter_count} encounter{memory.encounter_count === 1 ? "" : "s"}</footer>
      </button>}
    />
    {selected && <MemoryDetail memory={selected} onClose={() => setSelected(null)} />}
  </>;
}
function MemoryDetail({ memory, onClose }: { memory: ProjectMemory; onClose: () => void }) {
  const { dialogRef, handleKeyDown } = useDialog<HTMLDivElement>({ isOpen: true, onClose });
  return <div role="presentation" className="lt-memory-backdrop" onKeyDown={handleKeyDown} onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
    {/* eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions */}
    <div ref={dialogRef} tabIndex={-1} role="dialog" aria-modal="true" aria-labelledby="memory-detail-title" className="lt-memory-dialog" onMouseDown={(e) => e.stopPropagation()}>
      <header className="lt-memory-heading"><span className="lt-memory-id">{memory.id}</span><h2 id="memory-detail-title">{memory.name}</h2><ModalCloseButton label="Close Project Memory detail" onClick={onClose} /></header>
      <div className="lt-memory-chips"><Chip text={memory.malformed ? "malformed" : memory.status} /><Chip text={memory.relationship} /></div>
      <section className="lt-memory-markdown"><MarkdownRenderer content={memory.body || "_No readable memory._"} /></section>
      <details><summary>Repository and encounter provenance</summary><dl><dt>Repository path</dt><dd><code>{memory.repository_path || "unavailable"}</code></dd><dt>Remote</dt><dd><code>{memory.remote_url || "none"}</code></dd><dt>Local availability</dt><dd>{memory.available ? "available" : "unavailable on this machine"}</dd></dl>{memory.encounters.map((encounter, index) => <article className="lt-memory-encounter" key={`${encounter.timestamp}-${index}`}><strong>{encounter.timestamp} · {encounter.trigger}</strong><dl><dt>Actor</dt><dd>{encounter.actor}</dd><dt>Context</dt><dd>{encounter.context ?? "none"}</dd><dt>Commit</dt><dd><code>{encounter.commit ?? "unknown"}</code></dd><dt>Branch</dt><dd>{encounter.branch ?? "detached or unknown"}</dd><dt>Repository state</dt><dd>{encounter.dirty ? "dirty" : "clean"}</dd></dl><p>{encounter.observation}</p><ul>{encounter.evidence.map((e) => <li key={`${e.path}-${e.note}`}><code>{e.path}</code> — {e.note}</li>)}</ul></article>)}</details>
    </div>
  </div>;
}
function Chip({ text }: { text: string }) { return <span className="lt-memory-chip">{text}</span>; }
