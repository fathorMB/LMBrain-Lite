import "./DreamsView.css";
import { useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { useWikiNavigation } from "../../hooks/useWikiNavigation";
import { RefreshButton } from "../RefreshButton";
import { Icon } from "../Shared/Icon";
import { setCodeAnalysisFile } from "../CodeAnalysis/target";
import { setRoadmapTarget } from "../Roadmap/target";
import { ChipFilter, EmptyState } from "../Viz";
import { DreamCard, DreamDrawer, DreamRow } from "./DreamParts";
import { BOARD, CONFIDENCES, OTHER_COLUMN, columnOf, countBy, matchesFilter, planPrompt, type ArtifactLink } from "./model";

/** Dream Journal (#44): a triage board of what the lead noticed while dreaming. Read-only. */
export function DreamsView() {
  const { state, refreshWorkspaceData, navigateTo, showToast } = useWorkspace();
  const openWiki = useWikiNavigation();
  const dreams = state.dreams;
  const [view, setView] = useState("board");
  const [kinds, setKinds] = useState<string[]>([]);
  const [areas, setAreas] = useState<string[]>([]);
  const [confidences, setConfidences] = useState<string[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const shown = dreams.filter((dream) => matchesFilter(dream, { kinds, areas, confidences }));
  const selected = dreams.find((dream) => dream.id === selectedId) ?? null;
  const kindCounts = countBy(dreams.map((dream) => dream.classification));
  const areaCounts = countBy(dreams.flatMap((dream) => (dream.area ? [dream.area] : [])));
  const confidenceCounts = countBy(dreams.map((dream) => dream.confidence));
  const columns = [...BOARD, ...(shown.some((dream) => columnOf(dream) === OTHER_COLUMN.status) ? [OTHER_COLUMN] : [])];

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

  const follow = (link: ArtifactLink) => {
    if (link.kind === "roadmap") {
      setRoadmapTarget(link.milestone, link.task);
      navigateTo("roadmap");
    } else if (link.kind === "code") {
      setCodeAnalysisFile(link.path);
      navigateTo("code-analysis");
    } else if (link.kind === "wiki") {
      void openWiki(link.target);
    }
  };

  const copyPrompt = async () => {
    if (!selected) return;
    try {
      await navigator.clipboard.writeText(planPrompt(selected));
      showToast("Prompt copied. Paste it to the lead.");
    } catch {
      showToast("The clipboard is not available.");
    }
  };

  return (
    <div className="lt-dreams">
      <div className="lt-dreams-main">
        <header className="lt-dreams-head">
          <div className="lt-dreams-notice">
            <Icon name="visibility" size={14} />
            <span>Read-only. A dream never becomes work by itself: you ask the lead to plan it, and you approve the plan.</span>
          </div>
          <div className="lt-dreams-actions" role="group" aria-label="Dream Journal actions">
            {dreams.length > 0 && <ChipFilter label="View" hideLabel value={view} onChange={setView} options={[{ value: "board", label: "Board" }, { value: "list", label: "List" }]} />}
            <RefreshButton onClick={refresh} loading={loading} />
          </div>
        </header>
        {error && (
          <div className="lt-critbox" role="alert">
            {error}
          </div>
        )}

        {dreams.length === 0 ? (
          <EmptyState
            illustration={<Icon name="dreams" size={28} />}
            title="No dreams yet"
            hint={
              <>
                Dreaming is a short session where the lead looks at the project with fresh eyes and writes down the technical and design debt it can ground in a file, a milestone or a task. It happens{" "}
                <b>only when you invite it</b>, with the dreaming prompt of the kit, and it changes nothing in the code or the plan. A session can end with zero records: that is a good result too.
              </>
            }
          />
        ) : (
          <>
            <div className="lt-dreams-filters">
              <ChipFilter label="Kind" multiple value={kinds} onChange={setKinds} options={[...kindCounts.entries()].map(([value, count]) => ({ value, label: value.replace(/-/g, " "), count }))} />
              {areaCounts.size > 0 && <ChipFilter label="Area" multiple value={areas} onChange={setAreas} options={[...areaCounts.entries()].sort((a, b) => b[1] - a[1]).map(([value, count]) => ({ value, count }))} />}
              <ChipFilter label="Confidence" multiple value={confidences} onChange={setConfidences} options={CONFIDENCES.filter((value) => confidenceCounts.has(value)).map((value) => ({ value, count: confidenceCounts.get(value) }))} />
            </div>

            {shown.length === 0 ? (
              <EmptyState compact title="No dreams match these filters" hint="Clear a chip to see more." />
            ) : view === "board" ? (
              <div className="lt-dreams-board" style={{ gridTemplateColumns: `repeat(${columns.length}, minmax(200px, 1fr))` }}>
                {columns.map((column) => {
                  const items = shown.filter((dream) => columnOf(dream) === column.status);
                  return (
                    <section key={column.status} className={`lt-dreams-col lt-dreams-col--${column.status}`} aria-label={`${column.label}: ${items.length}`}>
                      <h3>
                        {column.label} <span>{items.length}</span>
                      </h3>
                      <p className="lt-dim">{column.hint}</p>
                      <div className="lt-dreams-col-list lt-stagger">
                        {items.map((dream, index) => (
                          <DreamCard key={dream.path} dream={dream} index={index} selected={dream.id === selectedId} onOpen={() => setSelectedId(dream.id)} />
                        ))}
                      </div>
                    </section>
                  );
                })}
              </div>
            ) : (
              <div className="lt-dreams-list lt-stagger" aria-label={`${shown.length} dreams`}>
                {shown.map((dream) => (
                  <DreamRow key={dream.path} dream={dream} selected={dream.id === selectedId} onOpen={() => setSelectedId(dream.id)} />
                ))}
              </div>
            )}
          </>
        )}
      </div>
      {selected && <DreamDrawer key={selected.id} dream={selected} onClose={() => setSelectedId(null)} onFollow={follow} onCopyPrompt={() => void copyPrompt()} />}
    </div>
  );
}
