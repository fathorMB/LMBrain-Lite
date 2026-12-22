import { useEffect, useRef, useState, type DragEvent } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { approveLook, requestMilestoneChanges } from "../../lib/commands";
import type { Milestone } from "../../types";
import { AnimatedNumber, CHIP_ALL, ChipFilter, EmptyState, SegmentBar, Skeleton, statusColor } from "../Viz";
import { Icon } from "../Shared/Icon";
import { Modal } from "../Shared/Modal";
import { setCodeAnalysisTarget } from "../CodeAnalysis/target";
import { useCodeHistory } from "../CodeAnalysis/useCodeAnalysis";
import { setVisualReviewTarget } from "../VisualReview/target";
import { useMilestoneReviews } from "../VisualReview/useMilestoneReviews";
import { JourneyLane, MilestoneCard } from "./RoadmapParts";
import { ROADMAP_STATUSES, journeyOrder, moveId, statusCounts } from "./model";
import { takeRoadmapTarget } from "./target";
import { useFlip } from "./useFlip";
import { useRoadmapHistory } from "./useRoadmapHistory";
import "./roadmap.css";

/** How long a card glows after its approval. */
const GLOW_MS = 1800;

export function RoadmapView() {
  const { state, approveMilestone, reorderMilestones, navigateTo, showToast, refreshWorkspaceData } = useWorkspace();
  const codeHeads = useCodeHistory();
  const roadmap = state.roadmap;
  const history = useRoadmapHistory(roadmap);
  const gamedev = state.currentWorkspace?.profile === "gamedev";
  const inReview = gamedev ? (roadmap?.milestones ?? []).filter((m) => m.status === "review").map((m) => m.id) : [];
  const lookReviews = useMilestoneReviews(inReview, roadmap);
  // A link from Pulse opens a milestone, and can show one of its tasks.
  const [target] = useState(() => takeRoadmapTarget());
  const [open, setOpen] = useState<Set<string>>(() => new Set(target ? [target.milestone] : []));
  const [busy, setBusy] = useState<string | null>(null);
  const [focusTask, setFocusTask] = useState<string | null>(() => (target?.task ? `${target.milestone}/${target.task}` : null));
  const [filter, setFilter] = useState<string>(CHIP_ALL);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [reviewChanges, setReviewChanges] = useState<string | null>(null);
  const [reviewNotes, setReviewNotes] = useState("");
  const [glow, setGlow] = useState<string | null>(null);
  const [drag, setDrag] = useState<{ id: string; over: number | null } | null>(null);
  const listRef = useRef<HTMLDivElement | null>(null);
  const reviewNotesRef = useRef<HTMLTextAreaElement>(null);
  useFlip(listRef);

  useEffect(() => {
    if (!focusTask) return;
    const row = document.querySelector<HTMLElement>(`[data-task="${CSS.escape(focusTask)}"]`);
    if (!row) return;
    row.scrollIntoView?.({ block: "center", behavior: "smooth" });
    row.classList.add("lt-task--target");
    const timer = window.setTimeout(() => {
      row.classList.remove("lt-task--target");
      setFocusTask(null);
    }, 2400);
    return () => window.clearTimeout(timer);
  }, [focusTask, roadmap]);

  // A link without a task shows the card of the milestone, one time.
  const focusCard = useRef(target && !target.task ? target.milestone : null);
  useEffect(() => {
    if (!focusCard.current || !roadmap) return;
    document.getElementById(`milestone-${focusCard.current}`)?.scrollIntoView?.({ block: "center", behavior: "smooth" });
    focusCard.current = null;
  }, [roadmap]);

  useEffect(() => {
    if (!glow) return;
    const timer = window.setTimeout(() => setGlow(null), GLOW_MS);
    return () => window.clearTimeout(timer);
  }, [glow]);

  if (!roadmap) {
    return (
      <div className="lt-stack">
        <Skeleton variant="block" height={90} label="Loading the roadmap" />
        <Skeleton variant="block" height={70} />
        <Skeleton variant="block" height={70} />
      </div>
    );
  }

  const milestones = roadmap.milestones;
  const counted = milestones.filter((m) => m.status !== "dropped");
  const total = counted.reduce((a, m) => a + m.total, 0);
  const done = counted.reduce((a, m) => a + m.done, 0);
  const blocked = counted.reduce((a, m) => a + m.blocked, 0);
  const proposed = milestones.filter((m) => m.status === "proposed").length;
  const counts = statusCounts(milestones);
  const shown = filter === CHIP_ALL ? milestones : milestones.filter((m) => m.status === filter);
  const canReorder = filter === CHIP_ALL;

  const isOpen = (m: Milestone) => (open.size === 0 ? m.status === "active" : open.has(m.id));
  const toggle = (id: string) =>
    setOpen((prev) => {
      const next = new Set(prev.size === 0 ? milestones.filter((m) => m.status === "active").map((m) => m.id) : prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const reorder = async (ids: string[]) => {
    if (ids.join() === milestones.map((m) => m.id).join()) return;
    setBusy("reorder");
    try {
      await reorderMilestones(ids);
    } finally {
      setBusy(null);
    }
  };

  const move = (index: number, dir: -1 | 1) => {
    const id = milestones[index]?.id;
    if (id) void reorder(moveId(milestones.map((m) => m.id), id, index + dir));
  };

  const approve = async (id: string) => {
    setBusy(id);
    try {
      await approveMilestone(id);
      setConfirming(null);
      setGlow(id);
      showToast(`${id} approved. The lead can start it.`);
    } finally {
      setBusy(null);
    }
  };

  const reviewVerdict = async (id: string, accept: boolean, notes: string[] = []) => {
    setBusy(id);
    try {
      if (accept) await approveLook(id);
      else await requestMilestoneChanges(id, notes);
      setReviewChanges(null);
      setReviewNotes("");
      showToast(accept ? `${id} accepted.` : `${id} returned to the lead.`);
      await refreshWorkspaceData();
    } catch (reason) {
      showToast(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(null);
    }
  };

  const showCard = (id: string) => {
    setFilter(CHIP_ALL);
    setOpen((prev) => new Set(prev.size === 0 ? [...milestones.filter((m) => m.status === "active").map((m) => m.id), id] : [...prev, id]));
    requestAnimationFrame(() => document.getElementById(`milestone-${id}`)?.scrollIntoView?.({ block: "start", behavior: "smooth" }));
  };

  /** The place before which the dragged card goes: the upper half of a card is before it, the lower half after it. */
  const dropPlace = (event: DragEvent<HTMLElement>, index: number) => {
    const box = event.currentTarget.getBoundingClientRect();
    return event.clientY < box.top + box.height / 2 ? index : index + 1;
  };

  const onDragOver = (event: DragEvent<HTMLElement>, index: number) => {
    if (!drag) return;
    event.preventDefault();
    const over = dropPlace(event, index);
    if (drag.over !== over) setDrag({ ...drag, over });
  };

  const onDrop = (event: DragEvent<HTMLElement>, index: number) => {
    event.preventDefault();
    if (!drag) return;
    const place = dropPlace(event, index);
    const ids = milestones.map((m) => m.id);
    const from = ids.indexOf(drag.id);
    // Removing the card first moves the later places up by one.
    const at = place > from ? place - 1 : place;
    setDrag(null);
    void reorder(moveId(ids, drag.id, at));
  };

  const overall = [
    { label: "done", value: done, color: statusColor("done") },
    { label: "open", value: total - done - blocked, color: statusColor("active") },
    { label: "blocked", value: blocked, color: statusColor("blocked") },
  ];

  return (
    <div className="lt-stack lt-roadmap">
      <section className="lt-roadmap-head" aria-label="Overall progress">
        <div className="lt-roadmap-overall">
          <div className="lt-eyebrow">Overall</div>
          <div className="lt-roadmap-big">
            <AnimatedNumber value={Math.round(total ? (done / total) * 100 : 0)} initial={0} />
            <small>%</small>
          </div>
        </div>
        <div className="lt-roadmap-overall-bar">
          <SegmentBar segments={overall} ariaLabel="Tasks of all milestones" legend height={8} />
          <div className="lt-dim lt-mono lt-roadmap-meta">
            {done}/{total} tasks · {milestones.length} milestone{milestones.length === 1 ? "" : "s"} · {proposed} waiting for approval
          </div>
        </div>
        <div className="lt-dim lt-roadmap-hint">You approve milestones and set their order. Everything else, ask the agent in chat.</div>
      </section>

      {milestones.length === 0 ? (
        <EmptyState
          illustration={<Icon name="roadmap" size={26} />}
          title="No milestones yet"
          hint="Ask the agent to propose the first one. It appears here as proposed, and you approve it."
        />
      ) : (
        <>
          <JourneyLane milestones={journeyOrder(milestones)} onSelect={showCard} />

          <div className="lt-roadmap-tools">
            <ChipFilter
              label="Status"
              hideLabel
              value={filter}
              onChange={setFilter}
              allLabel="All"
              allCount={milestones.length}
              options={ROADMAP_STATUSES.filter((status) => counts[status]).map((status) => ({ value: status, count: counts[status], color: statusColor(status) }))}
            />
            {!canReorder && <span className="lt-dim lt-roadmap-note">Show all milestones to change the order.</span>}
          </div>

          <div ref={listRef} className="lt-roadmap-list">
            {shown.map((m) => {
              const index = milestones.indexOf(m);
              // In a gamedev project, the verdict waits for the review records:
              // the operator examines the captures of a visual review first.
              const records = lookReviews?.byMilestone.get(m.id);
              const reviewed = (records?.length ?? 0) > 0;
              const verdict = m.status === "review" && !reviewed && (!gamedev || records !== undefined);
              return (
                <MilestoneCard
                  key={m.id}
                  milestone={m}
                  index={index}
                  count={milestones.length}
                  expanded={isOpen(m)}
                  log={history.log}
                  leadTime={history.leadTimes.get(m.id)}
                  codeHeads={codeHeads}
                  busy={busy !== null}
                  canReorder={canReorder}
                  confirming={confirming === m.id}
                  glowing={glow === m.id}
                  dragging={drag?.id === m.id}
                  dropBefore={drag !== null && drag.over === index && drag.id !== m.id}
                  onToggle={() => toggle(m.id)}
                  onMove={(dir) => move(index, dir)}
                  onAskApprove={() => setConfirming(m.id)}
                  onConfirmApprove={() => void approve(m.id)}
                  onCancelApprove={() => setConfirming(null)}
                  onOpenCode={(milestone) => {
                    setCodeAnalysisTarget(milestone);
                    navigateTo("code-analysis");
                  }}
                  onApproveLook={verdict ? () => void reviewVerdict(m.id, true) : undefined}
                  onRequestLookChanges={verdict ? () => setReviewChanges(m.id) : undefined}
                  onOpenLookReview={
                    m.status === "review" && reviewed
                      ? () => {
                          setVisualReviewTarget(m.id);
                          navigateTo("visual-review");
                        }
                      : undefined
                  }
                  lookReviewNote={
                    gamedev && verdict && m.tasks.some((task) => task.kind && task.state !== "dropped")
                      ? (lookReviews?.problem ?? "A look, feel or audio task has no recorded review.")
                      : undefined
                  }
                  onDragStart={(event) => {
                    event.dataTransfer.effectAllowed = "move";
                    event.dataTransfer.setData("text/plain", m.id);
                    const card = event.currentTarget.closest(".lt-mscard");
                    if (card) event.dataTransfer.setDragImage(card, 24, 24);
                    setDrag({ id: m.id, over: null });
                  }}
                  onDragOver={(event) => onDragOver(event, index)}
                  onDrop={(event) => onDrop(event, index)}
                  onDragEnd={() => setDrag(null)}
                />
              );
            })}
            {drag && drag.over === milestones.length && <div className="lt-roadmap-dropend" aria-hidden="true" />}
          </div>
        </>
      )}
      <Modal
        isOpen={reviewChanges !== null}
        onClose={() => { setReviewChanges(null); setReviewNotes(""); }}
        title={`Request changes for ${reviewChanges ?? "milestone"}`}
        initialFocusRef={reviewNotesRef}
        subtitle="Add one task with the work that the lead must change."
        maxWidth={520}
      >
        <form className="lt-stack" onSubmit={(event) => {
          event.preventDefault();
          if (reviewChanges && reviewNotes.trim()) void reviewVerdict(reviewChanges, false, [reviewNotes.trim()]);
        }}>
          <label className="lt-field">
            <span>Change notes</span>
            <textarea ref={reviewNotesRef} value={reviewNotes} onChange={(event) => setReviewNotes(event.target.value)} rows={5} required />
          </label>
          <div className="lt-roadmap-review-actions">
            <button type="button" className="lt-btn lt-btn--ghost" onClick={() => { setReviewChanges(null); setReviewNotes(""); }}>Cancel</button>
            <button type="submit" className="lt-btn lt-btn--primary" disabled={!reviewNotes.trim() || busy !== null}>Request changes</button>
          </div>
        </form>
      </Modal>
    </div>
  );
}
