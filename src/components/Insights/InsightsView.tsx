import "./InsightsView.css";
import { useCallback, useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getInsights } from "../../lib/commands";
import type { ActivitySeries, ActorSplit, InsightsData } from "../../types";
import { Card, Empty, Eyebrow, Pill } from "../Shared/Card";
import { PageHeader, PageShell } from "../Shared/PageLayout";
import { RefreshButton } from "../RefreshButton";

/** Actor kinds, in a fixed order with fixed tokens, so every chart on the page agrees. */
const KINDS: Array<{ kind: string; label: string; color: string }> = [
  { kind: "lead", label: "lead", color: "var(--cyan)" },
  { kind: "sub", label: "sub-agents", color: "var(--violet)" },
  { kind: "operator", label: "operator", color: "var(--good)" },
  { kind: "other", label: "other", color: "var(--muted)" },
];

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string" && value.trim()) return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}

function days(value: number): string {
  return `${value} day${value === 1 ? "" : "s"}`;
}

function hours(value: number): string {
  if (value >= 48) return `${(value / 24).toFixed(1)} days`;
  return `${value} h`;
}

/** Stacked bars per day, hand-rolled SVG on the existing tokens. */
export function ActivityChart({ series }: { series: ActivitySeries }) {
  const width = 640;
  const height = 160;
  const pad = { top: 8, right: 8, bottom: 22, left: 28 };
  const max = Math.max(1, ...series.buckets.map((bucket) => bucket.total));
  const innerW = width - pad.left - pad.right;
  const innerH = height - pad.top - pad.bottom;
  const slot = innerW / Math.max(1, series.buckets.length);
  const barW = Math.max(3, Math.min(28, slot * 0.7));
  return (
    <svg viewBox={`0 0 ${width} ${height}`} className="lt-insights-chart" role="img" aria-label={`Log entries per day, ${series.buckets.length} days`}>
      <line x1={pad.left} y1={pad.top + innerH} x2={width - pad.right} y2={pad.top + innerH} className="lt-insights-axis" />
      <text x={pad.left - 6} y={pad.top + 10} className="lt-insights-tick" textAnchor="end">
        {max}
      </text>
      <text x={pad.left - 6} y={pad.top + innerH} className="lt-insights-tick" textAnchor="end">
        0
      </text>
      {series.buckets.map((bucket, index) => {
        const x = pad.left + index * slot + (slot - barW) / 2;
        let y = pad.top + innerH;
        const first = index === 0;
        const last = index === series.buckets.length - 1;
        return (
          <g key={bucket.day}>
            <title>{`${bucket.day}: ${bucket.total} ${bucket.total === 1 ? "entry" : "entries"}`}</title>
            {KINDS.map(({ kind, color }) => {
              const count = bucket.by_kind.find((entry) => entry.kind === kind)?.count ?? 0;
              if (count === 0) return null;
              const h = (count / max) * innerH;
              y -= h;
              return <rect key={kind} x={x} y={y} width={barW} height={h} fill={color} rx={1.5} />;
            })}
            {(first || last) && (
              <text x={x + barW / 2} y={height - 6} className="lt-insights-tick" textAnchor={first ? "start" : "end"}>
                {bucket.day.slice(5)}
              </text>
            )}
          </g>
        );
      })}
    </svg>
  );
}

function ActorBars({ split }: { split: ActorSplit }) {
  return (
    <div className="lt-insights-bars">
      {split.actors.map((actor) => {
        const color = KINDS.find((entry) => entry.kind === actor.kind)?.color ?? "var(--muted)";
        const share = split.denominator === 0 ? 0 : actor.entries / split.denominator;
        return (
          <div className="lt-insights-bar-row" key={actor.actor}>
            <span className="lt-mono lt-insights-bar-label" title={actor.actor}>
              {actor.actor}
            </span>
            <div className="lt-insights-bar-track" role="img" aria-label={`${actor.actor}: ${actor.entries} of ${split.denominator} entries`}>
              <div className="lt-insights-bar-fill" style={{ width: `${Math.round(share * 100)}%`, background: color }} />
            </div>
            <span className="lt-dim lt-insights-bar-value">
              {actor.entries}/{split.denominator} · {actor.targets_touched} target{actor.targets_touched === 1 ? "" : "s"}
            </span>
          </div>
        );
      })}
    </div>
  );
}

/**
 * Insights (#21): how the work is actually going over time, from the log.
 * Every number says what it rests on; unknown is never drawn as zero; a
 * section without enough history says so instead of drawing a flat line.
 */
export function InsightsView() {
  const { state } = useWorkspace();
  const [data, setData] = useState<InsightsData | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      setData(await getInsights());
    } catch (reason) {
      setError(errorMessage(reason, "Unable to compute insights."));
    } finally {
      setLoading(false);
    }
  }, []);

  // Recompute when the kit changes on disk: pulseData is refreshed by the watcher.
  useEffect(() => {
    void Promise.resolve().then(() => load());
  }, [load, state.pulseData]);

  if (error) {
    return (
      <PageShell archetype="dense">
        <PageHeader title="Insights" actions={<RefreshButton loading={loading} onClick={() => void load()} />} />
        <div className="lt-critbox" role="alert">
          {error}
        </div>
      </PageShell>
    );
  }

  if (!data) {
    return (
      <PageShell archetype="dense">
        <PageHeader title="Insights" actions={<RefreshButton loading={loading} onClick={() => void load()} />} />
        <Empty>Reading the log…</Empty>
      </PageShell>
    );
  }

  const { activity, lead_time, stalled, actors, cadence, delegation, worktrees, reliability } = data;

  return (
    <PageShell archetype="dense">
      <PageHeader title="Insights" actions={<RefreshButton loading={loading} onClick={() => void load()} />} />
      <div className="lt-insights-grid">
        <Card flat className="lt-insights-span">
          <Eyebrow>
            Activity over time · {activity.denominator} timestamped entr{activity.denominator === 1 ? "y" : "ies"}
            {activity.buckets.length > 0 ? ` over ${days(activity.span_days)}` : ""}
          </Eyebrow>
          {activity.enough ? (
            <>
              <ActivityChart series={activity} />
              <div className="lt-insights-legend">
                {KINDS.map(({ kind, label, color }) => (
                  <span key={kind}>
                    <i style={{ background: color }} /> {label}
                  </span>
                ))}
              </div>
            </>
          ) : (
            <Empty>
              {activity.denominator === 0
                ? "No log entries yet. The rhythm appears once the agent starts logging."
                : `Only ${activity.buckets.length} day${activity.buckets.length === 1 ? "" : "s"} with entries so far; the chart needs three before it says anything about rhythm.`}
            </Empty>
          )}
        </Card>

        <Card flat>
          <Eyebrow>
            Milestone lead time · {lead_time.milestones.length} of {lead_time.denominator} done milestone{lead_time.denominator === 1 ? "" : "s"}
          </Eyebrow>
          {lead_time.milestones.length === 0 ? (
            <Empty>{lead_time.denominator === 0 ? "No milestone is done yet." : "Every done milestone lacks a usable date; see the reliability notes."}</Empty>
          ) : (
            <>
              <div className="lt-insights-stat">
                median {lead_time.median_days !== null ? days(lead_time.median_days) : "—"}
                <span className="lt-dim"> from created to done, over {lead_time.milestones.length}</span>
              </div>
              <div className="lt-list">
                {lead_time.milestones.map((milestone) => (
                  <div className="lt-item" key={milestone.id}>
                    <span className="lt-mono lt-dim">{milestone.id}</span>
                    <div className="lt-item-grow">
                      <div className="lt-item-t">{milestone.title}</div>
                      <div className="lt-item-s">
                        {milestone.created} → {milestone.done_at}
                      </div>
                    </div>
                    <span className="lt-mono">{days(milestone.days)}</span>
                    {milestone.confidence === "updated-date" && <Pill kind="warn">lower confidence</Pill>}
                  </div>
                ))}
              </div>
              {lead_time.excluded.length > 0 && (
                <div className="lt-dim lt-insights-note">
                  Excluded {lead_time.excluded.length}: {lead_time.excluded.map((item) => `${item.id} (${item.reason})`).join("; ")}.
                </div>
              )}
            </>
          )}
        </Card>

        <Card flat>
          <Eyebrow>What is stuck</Eyebrow>
          {stalled.blocked_tasks.length === 0 && stalled.active.length === 0 ? (
            <Empty>No blocked task and no active milestone.</Empty>
          ) : (
            <>
              {stalled.active.map((milestone) => (
                <div className="lt-item" key={milestone.id}>
                  <span className="lt-mono lt-dim">{milestone.id}</span>
                  <div className="lt-item-grow">
                    <div className="lt-item-t">{milestone.title}</div>
                    <div className="lt-item-s">
                      {milestone.last_entry ? `last entry ${milestone.last_entry}` : "nothing logged against it"}
                    </div>
                  </div>
                  {milestone.days_idle !== null ? (
                    <Pill kind={milestone.stalled ? "crit" : "neutral"}>
                      {milestone.stalled ? "stalled · " : "idle "}
                      {days(milestone.days_idle)}
                    </Pill>
                  ) : (
                    <Pill kind="warn">no dates</Pill>
                  )}
                </div>
              ))}
              {stalled.blocked_tasks.map((task) => (
                <div className="lt-item" key={`${task.milestone_id}/${task.task_id}`}>
                  <span className="lt-mono lt-dim">
                    {task.milestone_id}/{task.task_id}
                  </span>
                  <div className="lt-item-grow">
                    <div className="lt-item-t">{task.title}</div>
                    {task.reason && <div className="lt-item-s">{task.reason}</div>}
                  </div>
                  <Pill kind="crit">blocked</Pill>
                </div>
              ))}
              <div className="lt-dim lt-insights-note">An active milestone with no entry for {stalled.stalled_after_days} days counts as stalled.</div>
            </>
          )}
        </Card>

        <Card flat>
          <Eyebrow>Actor split · {actors.denominator} entr{actors.denominator === 1 ? "y" : "ies"}</Eyebrow>
          {actors.actors.length === 0 ? <Empty>Nobody has logged anything yet.</Empty> : <ActorBars split={actors} />}
        </Card>

        <Card flat>
          <Eyebrow>Cadence</Eyebrow>
          {!cadence.last_entry ? (
            <Empty>No timestamped entry yet.</Empty>
          ) : (
            <dl className="lt-kv">
              <dt>Last entry</dt>
              <dd>
                {cadence.last_entry}
                {cadence.hours_since_last !== null ? ` · ${hours(cadence.hours_since_last)} ago` : ""}
              </dd>
              <dt>Longest gap</dt>
              <dd>
                {cadence.enough && cadence.longest_gap_hours !== null
                  ? `${hours(cadence.longest_gap_hours)} · ${cadence.longest_gap_from} → ${cadence.longest_gap_to}`
                  : "needs two entries"}
              </dd>
            </dl>
          )}
        </Card>

        {delegation && (
          <Card flat>
            <Eyebrow>Delegation · {delegation.total} request{delegation.total === 1 ? "" : "s"}</Eyebrow>
            <dl className="lt-kv">
              <dt>By state</dt>
              <dd>{delegation.by_state.map((entry) => `${entry.key} ${entry.count}`).join(" · ")}</dd>
              <dt>By tier</dt>
              <dd>{delegation.by_tier.map((entry) => `${entry.key} ${entry.count}`).join(" · ")}</dd>
              <dt>By host</dt>
              <dd>{delegation.by_host.length ? delegation.by_host.map((entry) => `${entry.key} ${entry.count}`).join(" · ") : "none dispatched yet"}</dd>
              <dt>Reworks</dt>
              <dd>
                {delegation.reworks} of {delegation.total}
                {delegation.context_not_reused > 0 ? ` · ${delegation.context_not_reused} without reused context` : ""}
              </dd>
            </dl>
          </Card>
        )}

        {worktrees && (
          <Card flat>
            <Eyebrow>Worktrees</Eyebrow>
            <dl className="lt-kv">
              <dt>Dispatched into one</dt>
              <dd>
                {worktrees.requests_in_worktrees} of {worktrees.requests_total} request{worktrees.requests_total === 1 ? "" : "s"}
              </dd>
              <dt>Distinct worktrees</dt>
              <dd>{worktrees.distinct_worktrees}</dd>
            </dl>
          </Card>
        )}

        <Card flat className="lt-insights-span lt-insights-reliability" role="note" aria-label="What these numbers rest on">
          <Eyebrow>What these numbers rest on</Eyebrow>
          <dl className="lt-kv">
            <dt>Log lines parsed</dt>
            <dd>
              {reliability.log_lines_parsed}
              {reliability.unparseable_timestamps > 0 ? ` · ${reliability.unparseable_timestamps} with an unparseable timestamp, excluded` : ""}
            </dd>
            <dt>Milestones</dt>
            <dd>
              {reliability.milestones_total}
              {reliability.milestones_without_created > 0 ? ` · ${reliability.milestones_without_created} without a created date` : ""}
              {reliability.done_without_logged_transition > 0 ? ` · ${reliability.done_without_logged_transition} done without a logged transition` : ""}
              {reliability.malformed_milestones > 0 ? ` · ${reliability.malformed_milestones} malformed` : ""}
            </dd>
            <dt>Computed</dt>
            <dd>{data.generated_at} · derived on read from the log and the milestone files; nothing is stored, scored or forecast</dd>
          </dl>
          {reliability.notes.length > 0 && (
            <ul className="lt-insights-notes">
              {reliability.notes.map((note) => (
                <li key={note}>{note}</li>
              ))}
            </ul>
          )}
        </Card>
      </div>
    </PageShell>
  );
}
