import "./InsightsView.css";
import { useCallback, useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getInsights, getProjectLog } from "../../lib/commands";
import { relativeTime } from "../../lib/logTime";
import type { InsightsData, LogEntry } from "../../types";
import { RefreshButton } from "../RefreshButton";
import { setRoadmapTarget } from "../Roadmap/target";
import { blockedSince, ageDays } from "../Pulse/model";
import { ChipFilter, EmptyState, KpiTile, Skeleton, actorColor } from "../Viz";
import { ActivityArea, ActorDonut, AgeingList, CalendarHeatmap, KindLegend, LeadTimeStrip } from "./InsightsCharts";
import { RANGES, dailySeries, dayLabel, delta, entriesOfDay, heatmapCells, type AgeItem } from "./model";

/** A blocked task is a problem after this many days. */
const BLOCKED_ALERT_DAYS = 3;
const LOG_DEPTH = 5000;

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string" && value.trim()) return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}

function hours(value: number): string {
  if (value >= 48) return `${(value / 24).toFixed(1)} days`;
  return `${value} h`;
}

/**
 * Insights (#21, #43): how the work goes over time, from the log. Every
 * number says what it rests on; an unknown is never drawn as zero; a section
 * without enough history says so instead of drawing a flat line.
 */
export function InsightsView() {
  const { state, navigateTo } = useWorkspace();
  const [range, setRange] = useState("30");
  const [data, setData] = useState<InsightsData | null>(null);
  const [log, setLog] = useState<LogEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [day, setDay] = useState<string | null>(null);
  const rangeDays = RANGES.find((option) => option.value === range)?.days ?? null;

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [insights, entries] = await Promise.all([getInsights(rangeDays ?? undefined), getProjectLog(LOG_DEPTH).catch(() => [] as LogEntry[])]);
      setData(insights);
      setLog(entries ?? []);
    } catch (reason) {
      setError(errorMessage(reason, "Unable to compute insights."));
    } finally {
      setLoading(false);
    }
  }, [rangeDays]);

  // Compute again when the kit changes on disk: the watcher refreshes pulseData.
  useEffect(() => {
    void Promise.resolve().then(() => load());
  }, [load, state.pulseData]);

  const openRoadmap = (milestone: string, task: string | null = null) => {
    setRoadmapTarget(milestone, task);
    navigateTo("roadmap");
  };

  const header = (
    <header className="lt-ins-head">
      <ChipFilter
        label="Range"
        hideLabel
        value={range}
        onChange={(value) => {
          setRange(value);
          setDay(null);
        }}
        options={RANGES.map((option) => ({ value: option.value, label: option.label }))}
      />
      <RefreshButton loading={loading} onClick={() => void load()} />
    </header>
  );

  if (error) {
    return (
      <div className="lt-ins">
        {header}
        <div className="lt-critbox" role="alert">
          {error}
        </div>
      </div>
    );
  }

  if (!data) {
    return (
      <div className="lt-ins">
        {header}
        <Skeleton variant="block" height={96} label="Reading the log" />
        <Skeleton variant="block" height={220} />
      </div>
    );
  }

  const { activity, lead_time, stalled, actors, cadence, reliability, totals, previous } = data;
  const points = dailySeries(activity.buckets, data.range_days);
  const heatPoints = data.range_days && data.range_days < 35 ? dailySeries(activity.buckets, 35) : points;
  const dayEntries = day ? entriesOfDay(log, day) : [];
  const stuck: AgeItem[] = [
    ...stalled.blocked_tasks.map((task) => ({
      key: `${task.milestone_id}/${task.task_id}`,
      label: `${task.milestone_id}/${task.task_id}`,
      title: task.title,
      detail: task.reason,
      age: ageDays(blockedSince({ ...task, state: "blocked" }, log)),
      threshold: BLOCKED_ALERT_DAYS,
      milestone: task.milestone_id,
      task: task.task_id,
    })),
    ...stalled.active.map((milestone) => ({
      key: milestone.id,
      label: milestone.id,
      title: milestone.title,
      detail: milestone.last_entry ? `idle since ${relativeTime(milestone.last_entry)}` : "nothing logged against it",
      age: milestone.days_idle === null ? null : Math.floor(milestone.days_idle),
      threshold: stalled.stalled_after_days,
      milestone: milestone.id,
      task: null,
    })),
  ].sort((a, b) => (b.age ?? -1) - (a.age ?? -1));
  const stalledCount = stalled.blocked_tasks.length + stalled.active.filter((milestone) => milestone.stalled).length;
  const rangeLabel = data.range_days ? `vs the ${data.range_days} days before` : undefined;

  return (
    <div className="lt-ins">
      {header}

      <div className="lt-ins-kpis lt-stagger">
        <KpiTile label="Log entries" value={totals.entries} delta={delta(totals.entries, previous?.entries)} deltaLabel={rangeLabel} hint={data.range_days ? undefined : "the whole history"} />
        <KpiTile
          label="Median lead time"
          value={totals.median_lead_days ?? 0}
          format={(value) => (totals.median_lead_days === null ? "—" : `${value.toFixed(1)} d`)}
          delta={delta(totals.median_lead_days, previous?.median_lead_days)}
          deltaLabel={rangeLabel}
          deltaGood="down"
          color="var(--status-done)"
          hint={totals.median_lead_days === null ? "no milestone done in the range" : `${totals.done_milestones} milestone${totals.done_milestones === 1 ? "" : "s"} done`}
        />
        <KpiTile label="Stalled" value={stalledCount} color={stalledCount > 0 ? "var(--crit)" : "var(--good)"} hint={`blocked tasks and milestones idle ${stalled.stalled_after_days}+ days`} />
        <KpiTile label="Active days" value={totals.active_days} delta={delta(totals.active_days, previous?.active_days)} deltaLabel={rangeLabel} color="var(--violet)" hint="days with log entries" />
      </div>

      <section className="lt-ins-card lt-ins-wide" aria-label="Activity">
        <div className="lt-ins-card-head">
          <div className="lt-ins-label">Activity · {activity.denominator} timestamped entr{activity.denominator === 1 ? "y" : "ies"}</div>
          <KindLegend />
        </div>
        {activity.denominator === 0 ? (
          <EmptyState compact title="No log entries in this range" hint="The rhythm appears once the agent logs its work." />
        ) : (
          <>
            {!activity.enough && <div className="lt-dim lt-ins-note">Only {activity.buckets.length} day(s) with entries: too few to say anything about rhythm yet.</div>}
            <ActivityArea key={range} points={points} selected={day} onSelect={setDay} />
          </>
        )}
        {day && (
          <div className="lt-ins-day">
            <div className="lt-ins-day-head">
              <b>{dayLabel(day)}</b> · {dayEntries.length} {dayEntries.length === 1 ? "entry" : "entries"}
              <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setDay(null)}>
                Clear the day
              </button>
            </div>
            <ol>
              {dayEntries.slice(0, 12).map((entry, index) => (
                <li key={`${entry.timestamp}-${index}`}>
                  <span className="lt-mono lt-dim">{entry.timestamp.slice(11, 16)}</span>
                  <span style={{ color: actorColor(entry.by) }}>{entry.by}</span>
                  <span className="lt-dim">{entry.kind}</span>
                  <span>{entry.message}</span>
                </li>
              ))}
            </ol>
          </div>
        )}
      </section>

      <div className="lt-ins-grid">
        <section className="lt-ins-card" aria-label="Cadence">
          <div className="lt-ins-label">Cadence</div>
          {heatPoints.length > 0 && <CalendarHeatmap cells={heatmapCells(heatPoints)} selected={day} onSelect={setDay} />}
          {!cadence.last_entry ? (
            <div className="lt-dim lt-ins-note">No timestamped entry yet.</div>
          ) : (
            <dl className="lt-kv lt-ins-kv">
              <dt>Last entry</dt>
              <dd>
                {relativeTime(cadence.last_entry)}
                {cadence.hours_since_last !== null ? ` · ${hours(cadence.hours_since_last)}` : ""}
              </dd>
              <dt>Longest gap</dt>
              <dd>{cadence.enough && cadence.longest_gap_hours !== null ? `${hours(cadence.longest_gap_hours)} · ${cadence.longest_gap_from} → ${cadence.longest_gap_to}` : "needs two entries"}</dd>
            </dl>
          )}
        </section>

        <section className="lt-ins-card" aria-label="Actor split">
          <div className="lt-ins-label">Actor split</div>
          {actors.actors.length === 0 ? <EmptyState compact title="Nobody logged anything in this range" /> : <ActorDonut actors={actors.actors} denominator={actors.denominator} />}
          {(actors.machines ?? []).length > 1 && (
            <dl className="lt-kv lt-ins-kv" aria-label="Split by machine">
              {(actors.machines ?? []).map((machine) => (
                <div key={machine.machine} style={{ display: "contents" }}>
                  <dt>{machine.machine}</dt>
                  <dd>
                    {machine.entries} of {actors.denominator} entries
                  </dd>
                </div>
              ))}
            </dl>
          )}
        </section>

        <section className="lt-ins-card" aria-label="Lead time">
          <div className="lt-ins-label">
            Lead time · {lead_time.milestones.length} done milestone{lead_time.milestones.length === 1 ? "" : "s"}
          </div>
          {lead_time.milestones.length === 0 ? (
            <EmptyState compact title={data.range_days ? "No milestone was done in this range" : "No milestone is done yet"} hint="A milestone counts from its created date to the log line that set it done." />
          ) : (
            <>
              <LeadTimeStrip key={range} milestones={lead_time.milestones} median={lead_time.median_days} onOpen={(id) => openRoadmap(id)} />
              {lead_time.low_confidence > 0 && <div className="lt-dim lt-ins-note">Hollow dots: no logged transition, so the updated date stands in (lower confidence).</div>}
            </>
          )}
        </section>

        <section className="lt-ins-card" aria-label="What is stuck">
          <div className="lt-ins-label">What is stuck</div>
          {stuck.length === 0 ? (
            <EmptyState compact title="Nothing is stuck" hint="No blocked task, and no active milestone." />
          ) : (
            <>
              <AgeingList items={stuck} onOpen={(item) => openRoadmap(item.milestone, item.task)} />
              <div className="lt-dim lt-ins-note">
                The mark on each bar is the limit: {BLOCKED_ALERT_DAYS} days for a blocked task, {stalled.stalled_after_days} days without a log entry for an active milestone.
              </div>
            </>
          )}
        </section>
      </div>

      <details className="lt-ins-card lt-ins-wide lt-ins-reliability" aria-label="What these numbers rest on">
        <summary>What these numbers rest on</summary>
        <dl className="lt-kv lt-ins-kv">
          <dt>Range</dt>
          <dd>{data.range_days ? `the last ${data.range_days} days for activity, actor split and lead time; stuck items and cadence are always now` : "the whole history"}</dd>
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
          <ul className="lt-ins-notes">
            {reliability.notes.map((note) => (
              <li key={note}>{note}</li>
            ))}
          </ul>
        )}
      </details>
    </div>
  );
}
