import { type DragEvent, type ReactNode } from "react";
import { relativeTime } from "../../lib/logTime";
import type { CodeSnapshotHead, LogEntry, Milestone, MilestoneLeadTime } from "../../types";
import { Pill } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { MilestoneCodeLine } from "../CodeAnalysis/CodeLinks";
import { ProgressRing, SegmentBar, Sparkline, TooltipRows, formatPercent, statusColor, useTooltip, type Segment } from "../Viz";
import { burnDown, shortDate, taskChanges, taskFlow } from "./model";

const TASK_COLOR = { done: statusColor("done"), open: statusColor("active"), blocked: statusColor("blocked"), dropped: statusColor("dropped") } as const;

function taskSegments(milestone: Milestone): Segment[] {
  const open = milestone.total - milestone.done - milestone.blocked;
  return [
    { label: "done", value: milestone.done, color: TASK_COLOR.done },
    { label: "open", value: open, color: TASK_COLOR.open },
    { label: "blocked", value: milestone.blocked, color: TASK_COLOR.blocked },
  ];
}

// ─── Journey lane ────────────────────────────────────────────────

function JourneyNode({ milestone, onSelect }: { milestone: Milestone; onSelect: () => void }) {
  const tooltip = useTooltip(
    <TooltipRows
      title={`${milestone.id} · ${milestone.title}`}
      rows={[
        ["Status", milestone.status],
        ["Tasks", `${milestone.done}/${milestone.total} done${milestone.blocked ? `, ${milestone.blocked} blocked` : ""}`],
      ]}
    />,
  );
  const color = statusColor(milestone.status);
  return (
    <li className={`lt-journey-node lt-journey-node--${milestone.status}`} style={{ ["--node" as string]: color }}>
      <button type="button" onClick={onSelect} aria-label={`${milestone.id} ${milestone.title}, ${milestone.status}, ${formatPercent(milestone.progress)} done. Show the card`} {...tooltip}>
        <ProgressRing value={milestone.progress} size={40} thickness={4} color={color} ariaLabel={`${milestone.id} progress`}>
          <span className="lt-journey-mark" aria-hidden="true">
            {milestone.status === "done" ? <Icon name="check" size={13} /> : milestone.status === "dropped" ? <Icon name="close" size={12} /> : Math.round(milestone.progress * 100)}
          </span>
        </ProgressRing>
        <span className="lt-journey-id">{milestone.id}</span>
      </button>
    </li>
  );
}

/** Every milestone on one track: done on the left, then where the project is and where it goes. */
export function JourneyLane({ milestones, onSelect }: { milestones: Milestone[]; onSelect: (id: string) => void }) {
  const done = milestones.filter((milestone) => milestone.status === "done").length;
  return (
    <nav className="lt-journey" aria-label={`Journey: ${done} of ${milestones.length} milestones done`}>
      <ol className="lt-journey-track lt-stagger">
        {milestones.map((milestone) => (
          <JourneyNode key={milestone.id} milestone={milestone} onSelect={() => onSelect(milestone.id)} />
        ))}
      </ol>
    </nav>
  );
}

// ─── Burn-down ───────────────────────────────────────────────────

function BurnDown({ milestone, log, onOpen }: { milestone: Milestone; log: LogEntry[]; onOpen: () => void }) {
  const points = burnDown(milestone, log);
  const first = points[0];
  const last = points[points.length - 1];
  const label =
    points.length >= 2 && first && last
      ? `Burn-down of ${milestone.id}: ${first.open} tasks to do on ${shortDate(first.at)}, ${last.open} now`
      : `Burn-down of ${milestone.id}: not enough log lines`;
  const tooltip = useTooltip(
    points.length >= 2 ? (
      <TooltipRows title="Tasks still to do" rows={points.slice(-5).map((point) => [shortDate(point.at), String(point.open)] as [string, string])} note="From the task lines of the log" />
    ) : null,
  );
  if (points.length < 2) return <span className="lt-ms-burn lt-dim">—</span>;
  return (
    <button type="button" className="lt-ms-burn" aria-label={`${label}. Show the tasks`} onClick={onOpen} {...tooltip}>
      <Sparkline data={points.map((point) => point.open)} width={88} height={26} ariaLabel={label} color={statusColor(milestone.status)} />
    </button>
  );
}

// ─── Milestone card ──────────────────────────────────────────────

export interface MilestoneCardProps {
  milestone: Milestone;
  index: number;
  count: number;
  expanded: boolean;
  log: LogEntry[];
  leadTime: MilestoneLeadTime | undefined;
  codeHeads: CodeSnapshotHead[];
  busy: boolean;
  /** False while a filter hides some milestones: the order is then not editable. */
  canReorder: boolean;
  confirming: boolean;
  glowing: boolean;
  dragging: boolean;
  dropBefore: boolean;
  onToggle: () => void;
  onMove: (direction: -1 | 1) => void;
  onAskApprove: () => void;
  onConfirmApprove: () => void;
  onCancelApprove: () => void;
  onOpenCode: (milestone: string) => void;
  onApproveLook?: () => void;
  onRequestLookChanges?: () => void;
  /** Gamedev: the milestone has a visual review, and that page takes the verdict. */
  onOpenLookReview?: () => void;
  /** Gamedev: the milestone has look, feel or audio tasks, but no review record. */
  missingLookReview?: boolean;
  onDragStart: (event: DragEvent<HTMLElement>) => void;
  onDragOver: (event: DragEvent<HTMLElement>) => void;
  onDrop: (event: DragEvent<HTMLElement>) => void;
  onDragEnd: () => void;
}

export function MilestoneCard(props: MilestoneCardProps) {
  const { milestone: m, expanded, log, leadTime, busy, canReorder, confirming } = props;
  const segments = taskSegments(m);
  const changes = expanded ? taskChanges(m, log) : new Map<string, string>();
  const classes = [
    "lt-mscard",
    `lt-mscard--${m.status}`,
    expanded ? "lt-mscard--open" : "",
    props.glowing ? "lt-mscard--glow" : "",
    props.dragging ? "lt-mscard--dragging" : "",
    props.dropBefore ? "lt-mscard--drop" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <article
      id={`milestone-${m.id}`}
      data-flip={m.id}
      className={classes}
      style={{ ["--status" as string]: statusColor(m.status) }}
      aria-label={`${m.id} ${m.title}`}
      onDragOver={props.onDragOver}
      onDrop={props.onDrop}
    >
      <div className="lt-mscard-head">
        {canReorder && (
          <span
            className="lt-mscard-grip"
            draggable
            role="presentation"
            title="Drag to reorder"
            onDragStart={props.onDragStart}
            onDragEnd={props.onDragEnd}
          >
            <Icon name="switch" size={14} />
          </span>
        )}
        <button type="button" className="lt-mscard-toggle" aria-expanded={expanded} onClick={props.onToggle}>
          <span className="lt-ms-chev" aria-hidden="true">
            <Icon name="right" size={14} />
          </span>
          <span className="lt-id">{m.id}</span>
          <span className="lt-mscard-title">{m.title}</span>
        </button>
        <Pill kind={m.status}>{m.status}</Pill>
        {m.status === "waiting" && m.waiting_reason && <span className="lt-flow-reason">{m.waiting_reason}</span>}
        {props.missingLookReview && <span className="lt-flow-reason">A look, feel or audio task has no recorded review.</span>}
        {m.malformed && <Pill kind="crit">malformed</Pill>}

        <div className="lt-mscard-progress">
          <SegmentBar segments={segments} ariaLabel={`Tasks of ${m.id}`} height={6} />
          <span className="lt-mscard-n">
            {m.done}/{m.total}
            {m.blocked ? ` · ${m.blocked} blocked` : ""}
          </span>
        </div>
        <BurnDown milestone={m} log={log} onOpen={props.onToggle} />

        <div className="lt-mscard-actions">
          {m.status === "proposed" && !confirming && (
            <button type="button" className="lt-btn lt-btn--primary" disabled={busy} onClick={props.onAskApprove}>
              Approve
            </button>
          )}
          {props.onApproveLook && props.onRequestLookChanges && (
            <>
              <button type="button" className="lt-btn lt-btn--ghost" disabled={busy} onClick={props.onRequestLookChanges}>Request changes</button>
              <button type="button" className="lt-btn lt-btn--primary" disabled={busy} onClick={props.onApproveLook}>Accept</button>
            </>
          )}
          {props.onOpenLookReview && (
            <button type="button" className="lt-btn lt-btn--primary" disabled={busy} onClick={props.onOpenLookReview}>
              <Icon name="visibility" size={14} /> Open Visual review
            </button>
          )}
          {canReorder && (
            <>
              <button type="button" className="lt-btn lt-btn--ghost lt-btn--icon" title="Move up" aria-label={`Move ${m.id} up`} disabled={props.index === 0 || busy} onClick={() => props.onMove(-1)}>
                <Icon name="up" size={14} />
              </button>
              <button
                type="button"
                className="lt-btn lt-btn--ghost lt-btn--icon"
                title="Move down"
                aria-label={`Move ${m.id} down`}
                disabled={props.index === props.count - 1 || busy}
                onClick={() => props.onMove(1)}
              >
                <Icon name="down" size={14} />
              </button>
            </>
          )}
        </div>
      </div>

      {confirming && (
        <div className="lt-mscard-confirm" role="alertdialog" aria-label={`Approve ${m.id}?`}>
          <Icon name="check_circle" size={16} />
          <span>
            Approve <b>{m.id}</b>? The lead can then start it. The approval is written to the milestone and the log.
          </span>
          <button type="button" className="lt-btn lt-btn--primary" disabled={busy} onClick={props.onConfirmApprove}>
            Approve {m.id}
          </button>
          <button type="button" className="lt-btn lt-btn--ghost" onClick={props.onCancelApprove}>
            Cancel
          </button>
        </div>
      )}

      <div className="lt-mscard-sub">
        {m.outcome && <span className="lt-mscard-outcome">{m.outcome}</span>}
        <span className="lt-mscard-dates">
          {m.created ? shortDate(m.created) : "?"} → {m.updated ? shortDate(m.updated) : "?"}
          {leadTime && (
            <span className="lt-mscard-lead" title={leadTime.confidence === "logged" ? "From the log" : "From the updated date"}>
              {" "}
              · lead time {leadTime.days.toFixed(1)} d
            </span>
          )}
        </span>
      </div>

      {expanded && (
        <div className="lt-mscard-body">
          {m.tasks.length === 0 ? (
            <div className="lt-dim lt-mscard-none">This milestone has no tasks.</div>
          ) : (
            <div className="lt-flow">
              {taskFlow(m.tasks).map((group) => (
                <section key={group.state} className={`lt-flow-col lt-flow-col--${group.state}`} aria-label={`${group.state} tasks`} style={{ ["--flow" as string]: TASK_COLOR[group.state] }}>
                  <h4>
                    {group.state} <span>{group.tasks.length}</span>
                  </h4>
                  {group.tasks.length === 0 ? (
                    <div className="lt-dim lt-flow-none">—</div>
                  ) : (
                    <ul>
                      {group.tasks.map((task) => (
                        <FlowTask key={task.id} milestone={m.id} id={task.id} title={task.title} reason={task.reason} waitsFor={task.waits_for ?? []} changed={changes.get(task.id) ?? null} />
                      ))}
                    </ul>
                  )}
                </section>
              ))}
            </div>
          )}
          <MilestoneCodeLine milestone={m.id} heads={props.codeHeads} onOpen={props.onOpenCode} />
          <div className="lt-dim lt-mono lt-mscard-path">{m.path}</div>
        </div>
      )}
    </article>
  );
}

function FlowTask({ milestone, id, title, reason, waitsFor = [], changed }: { milestone: string; id: string; title: string; reason: string | null; waitsFor?: string[]; changed: string | null }): ReactNode {
  return (
    <li className="lt-flow-task" data-task={`${milestone}/${id}`}>
      <span className="lt-mono lt-flow-id">{id}</span>
      <span className="lt-flow-title">{title}</span>
      {changed ? (
        <time className="lt-flow-when" dateTime={changed} title={changed}>
          {relativeTime(changed)}
        </time>
      ) : (
        <span />
      )}
      {reason && <span className="lt-flow-reason">{reason}</span>}
      {waitsFor.length > 0 && <span className="lt-flow-reason lt-mono">waits for {waitsFor.join(", ")}</span>}
    </li>
  );
}
