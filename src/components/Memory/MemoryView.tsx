import "./MemoryView.css";
import { useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { RefreshButton } from "../RefreshButton";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile } from "../Viz";
import { MemoryCard, MemoryDrawer } from "./MemoryParts";
import { RELATIONSHIPS, countBy, matchesFilter, relationshipColor } from "./model";

/** Project Memory (#42): what the lead learned about other repositories. Read-only. */
export function MemoryView() {
  const { state, refreshWorkspaceData, showToast } = useWorkspace();
  const memories = state.memories;
  const [status, setStatus] = useState<string>(CHIP_ALL);
  const [relationship, setRelationship] = useState<string>(CHIP_ALL);
  const [tags, setTags] = useState<string[]>([]);
  const [query, setQuery] = useState("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const shown = memories.filter((memory) => matchesFilter(memory, { status, relationship, tags, query }));
  const selected = memories.find((memory) => memory.id === selectedId) ?? null;
  const statusCounts = countBy(memories.map((memory) => memory.status));
  const relationshipCounts = countBy(memories.map((memory) => memory.relationship));
  const tagCounts = countBy(memories.flatMap((memory) => memory.tags));
  const encounters = memories.reduce((all, memory) => all + memory.encounter_count, 0);
  const filtered = status !== CHIP_ALL || relationship !== CHIP_ALL || tags.length > 0 || query.trim() !== "";

  const refresh = async () => {
    setLoading(true);
    setError(null);
    try {
      await refreshWorkspaceData();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Project Memory could not be refreshed.");
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="lt-mem">
      <div className="lt-mem-main">
        <header className="lt-mem-head">
          <div className="lt-mem-notice">
            <Icon name="visibility" size={14} />
            <span>Read-only. Ask the lead to remember or update a project; external repositories are never modified.</span>
          </div>
          <div aria-label="Project Memory actions" role="group">
            <RefreshButton onClick={refresh} loading={loading} />
          </div>
        </header>
        {error && (
          <div className="lt-critbox" role="alert">
            {error}
          </div>
        )}

        {memories.length === 0 ? (
          <EmptyState
            illustration={<Icon name="memory" size={28} />}
            title="No project memory yet"
            hint={
              <>
                Project memory keeps useful, evidence-backed facts about <b>other repositories</b> that this project meets: a dependency, a consumer, a tool. The lead writes a record when approved work leads it
                to another repository, with the files it read as evidence. This page only shows the records; ask the lead to remember or update one.
              </>
            }
          />
        ) : (
          <>
            <div className="lt-mem-kpis lt-stagger">
              <KpiTile label="Repositories" value={memories.length} hint={`${statusCounts.get("active") ?? 0} active`} />
              <KpiTile label="Encounters" value={encounters} color="var(--violet)" hint="visits by the lead" />
              <KpiTile label="Local copies" value={memories.filter((memory) => memory.available).length} color="var(--good)" hint="on this machine" />
            </div>

            <div className="lt-mem-filters">
              <label className="lt-mem-search">
                <Icon name="search" size={13} />
                <input type="search" value={query} placeholder="Search project memory…" aria-label="Search Project Memory" onChange={(event) => setQuery(event.target.value)} />
              </label>
              <ChipFilter label="Status" value={status} onChange={setStatus} allLabel="All" allCount={memories.length} options={["active", "archived"].filter((value) => statusCounts.has(value)).map((value) => ({ value, count: statusCounts.get(value) }))} />
              <ChipFilter
                label="Relationship"
                value={relationship}
                onChange={setRelationship}
                allLabel="All"
                allCount={memories.length}
                options={RELATIONSHIPS.filter((value) => relationshipCounts.has(value)).map((value) => ({ value, count: relationshipCounts.get(value), color: relationshipColor(value) }))}
              />
              {tagCounts.size > 0 && (
                <ChipFilter label="Tags" multiple value={tags} onChange={setTags} options={[...tagCounts.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([value, count]) => ({ value, count }))} />
              )}
            </div>

            {shown.length === 0 ? (
              <EmptyState compact title="No project memories match these filters" hint="Clear a chip or the search to see more." />
            ) : (
              <div className="lt-mem-grid lt-stagger" aria-label={filtered ? `${shown.length} of ${memories.length} project memories` : `${memories.length} project memories`}>
                {shown.map((memory, index) => (
                  <MemoryCard key={memory.path} memory={memory} index={index} selected={memory.id === selectedId} onOpen={() => setSelectedId(memory.id)} />
                ))}
              </div>
            )}
          </>
        )}
      </div>
      {selected && <MemoryDrawer key={selected.id} memory={selected} onClose={() => setSelectedId(null)} onError={(message) => showToast(message)} />}
    </div>
  );
}
