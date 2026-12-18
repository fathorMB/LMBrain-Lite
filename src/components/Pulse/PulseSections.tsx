import { useEffect, useRef, useState } from "react";
import { describeMcpChip } from "../../lib/mcpStatus";
import { relativeTime } from "../../lib/logTime";
import type { Diagnostic, LogEntry, Milestone, MilestoneSummary, Note, TaskRef } from "../../types";
import { Pill } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { AnimatedNumber, EmptyState, ProgressRing, Sparkline, TooltipRows, actorColor, statusColor, useTooltip, type Segment } from "../Viz";
import type { McpStatus } from "../../types";
import { AgentNote } from "./AgentNote";
import { SEVERITIES, actorInitial, blockedSince, diagnosticCounts, entryKey, kindIcon, milestoneTimes, type Severity } from "./model";

// ─── Header ──────────────────────────────────────────────────────

export function ActivityStrip({ days, onOpen }: { days: number[] | null; onOpen: () => void }) {
  const total = days?.reduce((all, day) => all + day, 0) ?? 0;
  const today = days?.[days.length - 1] ?? 0;
  const label = days ? `${total} log ${total === 1 ? "line" : "lines"} in the last ${days.length} days, ${today} today` : "Activity is loading";
  const tooltip = useTooltip(days ? <TooltipRows title="Last 14 days" rows={[["Log lines", String(total)], ["Today", String(today)]]} /> : null);
  return (
    <button type="button" className="lt-pulse-activity" aria-label={`${label}. Open Insights`} onClick={onOpen} {...tooltip}>
      <Sparkline data={days ?? []} width={140} height={30} ariaLabel={label} color={total > 0 ? "var(--cyan)" : "var(--dim)"} />
      <div>
        <div className="lt-pulse-activity-n">
          <AnimatedNumber value={total} initial={0} />
        </div>
        <div className="lt-dim">lines · 14 days</div>
      </div>
    </button>
  );
}

const MCP_TONE = { good: "lt-pulse-live--good", idle: "lt-pulse-live--idle", warn: "lt-pulse-live--warn" } as const;

/** The MCP status of #32 as a small live indicator. */
export function McpLive({ status, now, onOpen }: { status: McpStatus | null; now: number; onOpen: () => void }) {
  const view = describeMcpChip(status, now);
  const tooltip = useTooltip(
    <TooltipRows
      title={view.label}
      note={view.lines.map((line) => (
        <div key={line}>{line}</div>
      ))}
    />,
  );
  return (
    <button type="button" className={`lt-pulse-live ${MCP_TONE[view.tone]}`} aria-label={`${view.label}. Open the MCP view`} onClick={onOpen} {...tooltip}>
      <span className="lt-pulse-live-dot" aria-hidden="true" />
      {view.label}
    </button>
  );
}

// ─── Alert band ──────────────────────────────────────────────────

export function BlockedBand({ tasks, log, onOpen }: { tasks: TaskRef[]; log: LogEntry[]; onOpen: (task: TaskRef) => void }) {
  if (tasks.length === 0) return null;
  return (
    <section className="lt-pulse-blocked" role="alert" aria-label={`${tasks.length} blocked ${tasks.length === 1 ? "task" : "tasks"}`}>
      <span className="lt-pulse-blocked-icon" aria-hidden="true">
        <Icon name="bang" size={14} />
      </span>
      <div className="lt-pulse-blocked-list">
        {tasks.map((task) => {
          const since = blockedSince(task, log);
          return (
            <button type="button" key={`${task.milestone_id}/${task.task_id}`} className="lt-pulse-blocked-item" onClick={() => onOpen(task)}>
              <span className="lt-mono">
                {task.milestone_id}/{task.task_id}
              </span>
              <b>{task.title}</b>
              {task.reason && <span className="lt-pulse-blocked-reason">{task.reason}</span>}
              {since && <span className="lt-dim">blocked {relativeTime(since)}</span>}
            </button>
          );
        })}
      </div>
    </section>
  );
}

// ─── Hero ────────────────────────────────────────────────────────

export function MilestoneHero({ milestone, log, onOpenTask }: { milestone: Milestone | null; log: LogEntry[]; onOpenTask: (milestone: string, task: string | null) => void }) {
  if (!milestone) {
    return (
      <div className="lt-pulse-hero lt-pulse-hero--empty">
        <EmptyState
          illustration={<Icon name="roadmap" size={26} />}
          title="Nothing is active"
          hint="Approve a milestone on the Roadmap and ask the lead to start it."
        />
      </div>
    );
  }
  const times = milestoneTimes(milestone, log);
  const open = milestone.total - milestone.done - milestone.blocked;
  const dropped = milestone.tasks.filter((task) => task.state === "dropped");
  const segments: Segment[] = milestone.tasks.filter((task) => task.state !== "dropped").map((task) => ({
    key: task.id,
    label: `${task.id} ${task.state}`,
    value: 1,
    color: statusColor(task.state === "open" ? "active" : task.state),
    ariaLabel: `${task.id} ${task.title}, ${task.state}. Open it on the Roadmap`,
    tooltip: <TooltipRows title={`${task.id} · ${task.title}`} rows={[["State", task.state], ...(task.reason ? [["Reason", task.reason] as [string, string]] : [])]} />,
    onSelect: () => onOpenTask(milestone.id, task.id),
  }));
  return (
    <div className="lt-pulse-hero">
      <ProgressRing size={188} thickness={16} segments={segments} total={Math.max(milestone.total, 1)} ariaLabel={`Tasks of ${milestone.id}: ${milestone.done} done, ${open} open, ${milestone.blocked} blocked`}>
        <span className="lt-pulse-hero-pct">
          <AnimatedNumber value={Math.round(milestone.progress * 100)} initial={0} />
          <small>%</small>
        </span>
      </ProgressRing>
      <div className="lt-pulse-hero-text">
        <div className="lt-eyebrow">{milestone.status === "review" ? "Operator review" : "Active milestone"}</div>
        <h2>
          <button type="button" className="lt-pulse-hero-id" onClick={() => onOpenTask(milestone.id, null)}>
            {milestone.id}
          </button>{" "}
          {milestone.title}
        </h2>
        {milestone.outcome && <p className="lt-pulse-hero-outcome">{milestone.outcome}</p>}
        <div className="lt-pulse-hero-times">
          {times.started && <span>started {relativeTime(times.started)}</span>}
          {times.lastChange && <span>last change {relativeTime(times.lastChange)}</span>}
        </div>
        <ul className="lt-pulse-hero-counts" aria-label="Task counts">
          <li style={{ ["--c" as string]: statusColor("done") }}>
            <b>{milestone.done}</b> done
          </li>
          <li style={{ ["--c" as string]: statusColor("active") }}>
            <b>{open}</b> open
          </li>
          <li style={{ ["--c" as string]: statusColor("blocked") }}>
            <b>{milestone.blocked}</b> blocked
          </li>
        </ul>
        {dropped.length > 0 && (
          <ul className="lt-pulse-dropped-tasks" aria-label="Dropped tasks">
            {dropped.map((task) => (
              <li key={task.id}>
                <button
                  type="button"
                  className="lt-btn lt-btn--ghost"
                  aria-label={`${task.id} ${task.title}, dropped. Open it on the Roadmap`}
                  onClick={() => onOpenTask(milestone.id, task.id)}
                >
                  <span className="lt-mono">{task.id}</span>
                  <del>{task.title}</del>
                  <span>dropped</span>
                </button>
                {task.reason && <span>{task.reason}</span>}
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  );
}

// ─── Note and queue ──────────────────────────────────────────────

export function NoteCard({ note }: { note: Note | null }) {
  return (
    <section className="lt-pulse-panel lt-pulse-note" aria-label="Agent note">
      <div className="lt-pulse-label">Agent note</div>
      {note ? (
        <div className="lt-pulse-quote">
          <span className="lt-pulse-avatar" style={{ ["--actor" as string]: actorColor(note.by ?? "lead") }} aria-hidden="true">
            {actorInitial(note.by ?? "lead")}
          </span>
          <div style={{ minWidth: 0, flex: 1 }}>
            <AgentNote note={note} />
            {note.updated && <div className="lt-dim lt-pulse-note-age">{relativeTime(note.updated)}</div>}
          </div>
        </div>
      ) : (
        <div className="lt-dim lt-pulse-none">No note. The agent writes one here when you need to know something.</div>
      )}
    </section>
  );
}

export function UpNext({ queue, proposed, onApprove, onOpen }: { queue: MilestoneSummary[]; proposed: MilestoneSummary | null; onApprove: (id: string) => void; onOpen: (id: string) => void }) {
  return (
    <section className="lt-pulse-panel" aria-label="Up next">
      <div className="lt-pulse-label">Up next</div>
      {queue.length === 0 && !proposed && <div className="lt-dim lt-pulse-none">No approved milestones. Ask the agent for the next one.</div>}
      {queue.length > 0 && (
        <ol className="lt-pulse-queue">
          {queue.map((milestone, index) => (
            <li key={milestone.id}>
              <button type="button" onClick={() => onOpen(milestone.id)}>
                <span className="lt-pulse-queue-n">{index + 1}</span>
                <span className="lt-mono lt-pulse-queue-id">{milestone.id}</span>
                <span className="lt-pulse-queue-title">{milestone.title}</span>
                <span className="lt-dim">
                  {milestone.total} task{milestone.total === 1 ? "" : "s"}
                </span>
              </button>
            </li>
          ))}
        </ol>
      )}
      {proposed && (
        <div className="lt-pulse-proposed">
          <Pill kind="proposed">proposed</Pill>
          <span className="lt-mono">{proposed.id}</span>
          <span className="lt-pulse-queue-title">{proposed.title}</span>
          <button type="button" className="lt-btn lt-btn--primary" onClick={() => onApprove(proposed.id)}>
            <Icon name="check" size={14} />
            Approve {proposed.id}
          </button>
        </div>
      )}
    </section>
  );
}

// ─── Live log feed ───────────────────────────────────────────────

/** The keys of the entries that are new since the previous render; empty on the first render. */
function useNewEntries(entries: LogEntry[]): Set<string> {
  const seen = useRef<Set<string> | null>(null);
  const [fresh, setFresh] = useState<Set<string>>(() => new Set());
  const keys = entries.map(entryKey).join("\n");
  useEffect(() => {
    const now = new Set(keys ? keys.split("\n") : []);
    const before = seen.current;
    seen.current = now;
    if (!before) return;
    const added = [...now].filter((key) => !before.has(key));
    if (added.length === 0) return;
    setFresh(new Set(added));
    const timer = window.setTimeout(() => setFresh(new Set()), 2400);
    return () => window.clearTimeout(timer);
  }, [keys]);
  return fresh;
}

export function LogFeed({ entries, onOpenRoadmap }: { entries: LogEntry[]; onOpenRoadmap: () => void }) {
  const fresh = useNewEntries(entries);
  return (
    <section className="lt-pulse-panel lt-pulse-feed" aria-label="Live log">
      <div className="lt-pulse-label lt-pulse-label--row">
        <span>Live log</span>
        <button type="button" className="lt-btn lt-btn--ghost lt-pulse-link" onClick={onOpenRoadmap}>
          Roadmap
          <Icon name="arrow" size={12} />
        </button>
      </div>
      {entries.length === 0 ? (
        <EmptyState compact illustration={<Icon name="history" size={22} />} title="No log lines yet" hint="The agent writes one line for each action. They appear here as they happen." />
      ) : (
        <ol className="lt-feed" aria-live="polite">
          {entries.map((entry) => {
            const key = entryKey(entry);
            return (
              <li key={key} className={`lt-feed-item${fresh.has(key) ? " lt-feed-item--new" : ""}`} style={{ ["--actor" as string]: actorColor(entry.by) }}>
                <span className="lt-pulse-avatar" title={entry.by} aria-hidden="true">
                  {actorInitial(entry.by)}
                </span>
                <div className="lt-feed-body">
                  <div className="lt-feed-head">
                    <span className="lt-feed-by">{entry.by}</span>
                    <span className="lt-feed-kind">
                      <Icon name={kindIcon(entry.kind)} size={11} />
                      {entry.kind}
                    </span>
                    {entry.target && <span className="lt-mono lt-feed-target">{entry.target}</span>}
                    <time className="lt-feed-time" dateTime={entry.timestamp} title={entry.timestamp}>
                      {relativeTime(entry.timestamp)}
                    </time>
                  </div>
                  <div className="lt-feed-msg">{entry.message}</div>
                </div>
              </li>
            );
          })}
        </ol>
      )}
    </section>
  );
}

// ─── Health strip ────────────────────────────────────────────────

const SEVERITY_PILL: Record<Severity, string> = { error: "crit", warning: "warn", info: "neutral" };
const SEVERITY_LABEL: Record<Severity, [string, string]> = { error: ["error", "errors"], warning: ["warning", "warnings"], info: ["note", "notes"] };

export function HealthStrip({ diagnostics }: { diagnostics: Diagnostic[] }) {
  const [open, setOpen] = useState<Severity | null>(null);
  const counts = diagnosticCounts(diagnostics);
  const shown = open ? diagnostics.filter((diagnostic) => diagnostic.severity === open) : [];
  return (
    <section className="lt-pulse-panel" aria-label="Kit health">
      <div className="lt-pulse-label">Health</div>
      <div className="lt-pulse-health">
        {diagnostics.length === 0 ? (
          <span className="lt-pulse-chip lt-pulse-chip--ok">
            <Icon name="check" size={12} />
            All clear
          </span>
        ) : (
          SEVERITIES.filter((severity) => counts[severity] > 0).map((severity) => (
            <button
              type="button"
              key={severity}
              className={`lt-pulse-chip lt-pulse-chip--${severity}`}
              aria-expanded={open === severity}
              onClick={() => setOpen((current) => (current === severity ? null : severity))}
            >
              <b>{counts[severity]}</b> {SEVERITY_LABEL[severity][counts[severity] === 1 ? 0 : 1]}
              <Icon name={open === severity ? "up" : "down"} size={11} />
            </button>
          ))
        )}
      </div>
      {shown.length > 0 && (
        <ul className="lt-pulse-diags">
          {shown.map((diagnostic) => (
            <li key={diagnostic.id}>
              <Pill kind={SEVERITY_PILL[diagnostic.severity]}>{diagnostic.severity}</Pill>
              <div>
                <div>{diagnostic.message}</div>
                <div className="lt-dim">
                  {diagnostic.path ? `${diagnostic.path} · ` : ""}
                  {diagnostic.next_action}
                </div>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
