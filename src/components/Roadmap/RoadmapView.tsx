import { useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import type { Milestone } from "../../types";
import { Card, Empty, Eyebrow, Pill, ProgressBar } from "../Shared/Card";
import { TaskList } from "../Shared/ProjectBits";
import { Icon } from "../Shared/Icon";
import { MilestoneCodeLine } from "../CodeAnalysis/CodeLinks";
import { setCodeAnalysisTarget } from "../CodeAnalysis/target";
import { useCodeHistory } from "../CodeAnalysis/useCodeAnalysis";
import { takeRoadmapTarget } from "./target";
import "./roadmap.css";

export function RoadmapView() {
  const { state, approveMilestone, reorderMilestones, navigateTo } = useWorkspace();
  const codeHeads = useCodeHistory();
  const roadmap = state.roadmap;
  // A link from Pulse opens a milestone and shows one of its tasks.
  const [target] = useState(() => takeRoadmapTarget());
  const [open, setOpen] = useState<Set<string>>(() => new Set(target ? [target.milestone] : []));
  const [busy, setBusy] = useState<string | null>(null);
  const [focusTask, setFocusTask] = useState<string | null>(() => (target?.task ? `${target.milestone}/${target.task}` : null));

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

  if (!roadmap) return <Empty>Loading the roadmap…</Empty>;

  const milestones = roadmap.milestones;
  const counted = milestones.filter((m) => m.status !== "dropped");
  const total = counted.reduce((a, m) => a + m.total, 0);
  const done = counted.reduce((a, m) => a + m.done, 0);
  const proposed = milestones.filter((m) => m.status === "proposed").length;

  const isOpen = (m: Milestone) => (open.size === 0 ? m.status === "active" : open.has(m.id));
  const toggle = (id: string) =>
    setOpen((prev) => {
      const next = new Set(prev.size === 0 ? milestones.filter((m) => m.status === "active").map((m) => m.id) : prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const move = async (index: number, dir: -1 | 1) => {
    const target = index + dir;
    if (target < 0 || target >= milestones.length) return;
    const ids = milestones.map((m) => m.id);
    const a = ids[index]!;
    ids[index] = ids[target]!;
    ids[target] = a;
    setBusy("reorder");
    try {
      await reorderMilestones(ids);
    } finally {
      setBusy(null);
    }
  };

  const approve = async (id: string) => {
    setBusy(id);
    try {
      await approveMilestone(id);
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="lt-stack">
      <Card flat style={{ display: "flex", alignItems: "center", gap: 20, padding: "14px 20px" }}>
        <div>
          <Eyebrow style={{ margin: "0 0 2px" }}>Overall</Eyebrow>
          <div className="lt-big">
            {Math.round(total ? (done / total) * 100 : 0)}
            <small>%</small>
          </div>
        </div>
        <div style={{ flex: 1 }}>
          <ProgressBar value={total ? done / total : 0} />
          <div className="lt-dim lt-mono" style={{ fontSize: 11.5, marginTop: 6 }}>
            {done}/{total} tasks · {milestones.length} milestone{milestones.length === 1 ? "" : "s"} · {proposed} waiting for approval
          </div>
        </div>
        <div className="lt-dim" style={{ fontSize: 12.5, maxWidth: 300 }}>
          You approve milestones and set their order. Everything else, ask the agent in chat.
        </div>
      </Card>

      {milestones.length === 0 && (
        <Card dashed flat>
          <Empty>No milestones yet. Ask the agent to propose the first one. It appears here as proposed, and you approve it.</Empty>
        </Card>
      )}

      {milestones.map((m, index) => {
        const expanded = isOpen(m);
        return (
          <Card key={m.id} active={m.status === "active"} className={`lt-ms${expanded ? " lt-ms--open" : ""}`} style={{ padding: 0, overflow: "hidden" }} flat>
            <div
              className="lt-ms-head"
              role="button"
              tabIndex={0}
              aria-expanded={expanded}
              onClick={() => toggle(m.id)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  toggle(m.id);
                }
              }}
            >
              <span className="lt-ms-chev">
                <Icon name="right" size={14} />
              </span>
              <span className="lt-id">{m.id}</span>
              <div style={{ minWidth: 0 }}>
                <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
                  <span className="lt-ms-title">{m.title}</span>
                  <Pill kind={m.status}>{m.status}</Pill>
                  {m.malformed && <Pill kind="crit">malformed</Pill>}
                </div>
                {m.outcome && <div className="lt-ms-outcome">{m.outcome}</div>}
              </div>
              <div className="lt-ms-prog">
                <span className="lt-ms-n">
                  {m.done}/{m.total}
                  {m.blocked ? ` · ${m.blocked} blocked` : ""}
                </span>
                <ProgressBar value={m.progress} thin good={m.status === "done"} />
              </div>
              <div className="lt-ms-actions" role="presentation" onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()}>
                {m.status === "proposed" && (
                  <button type="button" className="lt-btn lt-btn--primary" disabled={busy !== null} onClick={() => void approve(m.id)}>
                    Approve
                  </button>
                )}
                <button
                  type="button"
                  className="lt-btn lt-btn--ghost lt-btn--icon"
                  title="Move up"
                  aria-label={`Move ${m.id} up`}
                  disabled={index === 0 || busy !== null}
                  onClick={() => void move(index, -1)}
                >
                  <Icon name="up" size={14} />
                </button>
                <button
                  type="button"
                  className="lt-btn lt-btn--ghost lt-btn--icon"
                  title="Move down"
                  aria-label={`Move ${m.id} down`}
                  disabled={index === milestones.length - 1 || busy !== null}
                  onClick={() => void move(index, 1)}
                >
                  <Icon name="down" size={14} />
                </button>
              </div>
            </div>
            {expanded && (
              <div className="lt-ms-body">
                <TaskList tasks={m.tasks} milestoneId={m.id} empty="This milestone has no tasks." />
                <MilestoneCodeLine
                  milestone={m.id}
                  heads={codeHeads}
                  onOpen={(milestone) => {
                    setCodeAnalysisTarget(milestone);
                    navigateTo("code-analysis");
                  }}
                />
                <div className="lt-dim lt-mono" style={{ fontSize: 11, marginTop: 10 }}>
                  {m.path}
                  {m.updated ? ` · updated ${m.updated}` : ""}
                </div>
              </div>
            )}
          </Card>
        );
      })}
    </div>
  );
}
