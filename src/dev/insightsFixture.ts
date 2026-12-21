// Dev-only Insights (#43). The data follows the range like the backend:
// activity, actors and lead time cover the range; stuck items and cadence are now.
import type { ActivityBucket, InsightsData, MilestoneLeadTime, RangeTotals } from "../types";

const DAY = 86_400_000;
const pad = (value: number) => String(value).padStart(2, "0");
const dayOf = (daysAgo: number) => {
  const at = new Date(Date.now() - daysAgo * DAY);
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
};
const stamp = (daysAgo: number, time = "10:00") => `${dayOf(daysAgo)}T${time}`;

/** A busy history: work on weekdays, more in the last weeks, a quiet gap 40 days ago. */
function buckets(): Array<ActivityBucket & { daysAgo: number }> {
  const out: Array<ActivityBucket & { daysAgo: number }> = [];
  for (let daysAgo = 89; daysAgo >= 0; daysAgo -= 1) {
    const weekday = new Date(Date.now() - daysAgo * DAY).getDay();
    if (weekday === 0 || (weekday === 6 && daysAgo % 3 !== 0)) continue;
    if (daysAgo >= 38 && daysAgo <= 44) continue;
    const base = 2 + ((daysAgo * 7) % 5) + (daysAgo < 20 ? 3 : 0);
    const lead = Math.ceil(base * 0.6);
    const sub = daysAgo % 4 === 0 ? 0 : Math.floor(base * 0.3);
    const operator = daysAgo % 5 === 0 ? 1 : 0;
    const total = lead + sub + operator;
    out.push({ daysAgo, day: dayOf(daysAgo), total, by_kind: [{ kind: "lead", count: lead }, ...(sub ? [{ kind: "sub", count: sub }] : []), ...(operator ? [{ kind: "operator", count: operator }] : [])] });
  }
  return out;
}

const LEAD: Array<MilestoneLeadTime & { daysAgo: number }> = [
  { daysAgo: 70, id: "M-01", title: "Project skeleton", created: dayOf(78), done_at: stamp(70, "17:20"), days: 8.3, confidence: "logged" },
  { daysAgo: 48, id: "M-02", title: "Login flow", created: dayOf(66), done_at: stamp(48, "11:05"), days: 18.0, confidence: "logged" },
  { daysAgo: 25, id: "M-03", title: "Admin dashboard", created: dayOf(37), done_at: stamp(25, "09:40"), days: 12.1, confidence: "logged" },
  { daysAgo: 12, id: "M-04", title: "Export to CSV", created: dayOf(22), done_at: stamp(12), days: 10.0, confidence: "updated-date" },
  { daysAgo: 4, id: "M-05", title: "Audit trail", created: dayOf(9), done_at: stamp(4, "16:30"), days: 5.2, confidence: "logged" },
];

function median(values: number[]): number | null {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return Math.round((sorted.length % 2 ? sorted[mid]! : (sorted[mid - 1]! + sorted[mid]!) / 2) * 10) / 10;
}

function totals(from: number, to: number, all: ReturnType<typeof buckets>): RangeTotals {
  const inRange = all.filter((bucket) => bucket.daysAgo >= from && bucket.daysAgo < to);
  const lead = LEAD.filter((item) => item.daysAgo >= from && item.daysAgo < to);
  return { entries: inRange.reduce((sum, b) => sum + b.total, 0), active_days: inRange.length, done_milestones: lead.length, median_lead_days: median(lead.map((item) => item.days)) };
}

const EMPTY: InsightsData = {
  generated_at: stamp(0, "12:00"),
  range_days: null,
  totals: { entries: 0, active_days: 0, done_milestones: 0, median_lead_days: null },
  previous: null,
  activity: { buckets: [], span_days: 0, denominator: 0, enough: false },
  lead_time: { milestones: [], excluded: [], median_days: null, denominator: 0, low_confidence: 0 },
  stalled: { blocked_tasks: [], active: [], stalled_after_days: 21 },
  actors: { actors: [], denominator: 0, machines: [] },
  cadence: { last_entry: null, hours_since_last: null, longest_gap_hours: null, longest_gap_from: null, longest_gap_to: null, enough: false },
  reliability: { log_lines_parsed: 0, unparseable_timestamps: 0, milestones_total: 0, milestones_without_created: 0, done_without_logged_transition: 0, malformed_milestones: 0, notes: [] },
};

/** `?mock&insights=empty` (or `pulse=empty`) shows a project with no history. */
export function insightsFixture(rangeDays: number | null): InsightsData {
  const query = new URLSearchParams(window.location.search);
  if (query.get("insights") === "empty" || query.get("pulse") === "empty") return { ...EMPTY, range_days: rangeDays };

  const all = buckets();
  const range = rangeDays ?? 10_000;
  const inRange = all.filter((bucket) => bucket.daysAgo < range);
  const lead = LEAD.filter((item) => item.daysAgo < range);
  const denominator = inRange.reduce((sum, b) => sum + b.total, 0);
  const kindTotal = (kind: string) => inRange.reduce((sum, b) => sum + (b.by_kind.find((item) => item.kind === kind)?.count ?? 0), 0);
  const sub = kindTotal("sub");
  return {
    generated_at: stamp(0, "12:00"),
    range_days: rangeDays,
    totals: totals(0, range, all),
    previous: rangeDays ? totals(range, range * 2, all) : null,
    activity: { buckets: inRange.map(({ day, total, by_kind }) => ({ day, total, by_kind })), span_days: Math.min(range, 90), denominator, enough: inRange.length >= 3 },
    lead_time: { milestones: lead.map((item) => ({ id: item.id, title: item.title, created: item.created, done_at: item.done_at, days: item.days, confidence: item.confidence })), excluded: [], median_days: median(lead.map((item) => item.days)), denominator: lead.length, low_confidence: lead.filter((item) => item.confidence !== "logged").length },
    stalled: {
      blocked_tasks: [{ milestone_id: "M-02", task_id: "T-06", title: "Deploy to staging", reason: "needs ATLAS_STAGING_KEY" }],
      active: [{ id: "M-02", title: "Login flow", last_entry: stamp(0, "11:52"), days_idle: 0, stalled: false }, { id: "M-07", title: "SSO with SAML", last_entry: stamp(26), days_idle: 26, stalled: true }],
      stalled_after_days: 21,
    },
    actors: {
      actors: [
        { actor: "lead", kind: "lead", entries: kindTotal("lead"), targets_touched: 14 },
        { actor: "sub:tests", kind: "sub", entries: Math.ceil(sub * 0.6), targets_touched: 6 },
        { actor: "sub:explore", kind: "sub", entries: Math.floor(sub * 0.4), targets_touched: 4 },
        { actor: "operator", kind: "operator", entries: kindTotal("operator"), targets_touched: 5 },
      ].filter((actor) => actor.entries > 0),
      denominator,
      machines: [
        { machine: "studio", entries: Math.ceil(denominator * 0.62) },
        { machine: "laptop", entries: Math.floor(denominator * 0.38) },
      ],
    },
    cadence: { last_entry: stamp(0, "11:52"), hours_since_last: Math.max(0, Math.round((Date.now() - new Date(`${stamp(0, "11:52")}`).getTime()) / 3_600_000)), longest_gap_hours: 7 * 24 + 3, longest_gap_from: stamp(45, "18:00"), longest_gap_to: stamp(37, "09:00"), enough: true },
    reliability: {
      log_lines_parsed: all.reduce((sum, b) => sum + b.total, 0),
      unparseable_timestamps: 1,
      milestones_total: 7,
      milestones_without_created: 0,
      done_without_logged_transition: 1,
      malformed_milestones: 0,
      notes: ["1 log line(s) with an unparseable timestamp are excluded from activity, actor split and cadence.", "1 milestone(s) are done without a logged status transition; their lead time uses the updated date and is marked lower confidence."],
    },
  };
}
