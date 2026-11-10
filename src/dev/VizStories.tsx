import { useState, type ReactNode } from "react";
import { scaleBand, scaleLinear } from "d3-scale";
import {
  AnimatedNumber,
  ChartFrame,
  ChipFilter,
  DetailDrawer,
  EmptyState,
  KpiTile,
  Legend,
  MOTION_EVENT,
  MOTION_STORAGE_KEY,
  ProgressRing,
  SegmentBar,
  Skeleton,
  Sparkline,
  TooltipLayer,
  TooltipRows,
  actorColor,
  formatCompact,
  formatPercent,
  hideTooltip,
  seriesColor,
  showTooltip,
  statusColor,
  useMotion,
  useTooltip,
  type ElementSize,
  type Segment,
} from "../components/Viz";

// Dev-only page (`?mock&viz`): each shared visual component in each state.

const TREND = [12, 14, 13, 17, 21, 19, 24, 28, 27, 33, 38, 41];
const FALLING = [9, 9, 8, 8, 6, 7, 5, 4, 4, 3, 3, 2];
const STATUSES = ["done", "active", "approved", "proposed", "blocked", "dropped"] as const;
const ACTORS = ["lead", "sub:reviewer", "operator"];
const LANGUAGES = [
  { label: "TypeScript", value: 412 },
  { label: "Rust", value: 268 },
  { label: "CSS", value: 96 },
  { label: "Markdown", value: 74 },
  { label: "TOML", value: 18 },
];
const WORK: Segment[] = [
  { label: "Done", value: 14, color: statusColor("done") },
  { label: "Active", value: 5, color: statusColor("active") },
  { label: "Blocked", value: 2, color: statusColor("blocked") },
  { label: "Proposed", value: 4, color: statusColor("proposed") },
];

function Story({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  return (
    <section className="lt-card lt-card--flat" style={{ padding: 18, display: "grid", gap: 14 }}>
      <div>
        <h3 style={{ margin: 0 }}>{title}</h3>
        {note && <div className="lt-empty" style={{ padding: "4px 0 0" }}>{note}</div>}
      </div>
      {children}
    </section>
  );
}

function Swatches({ title, items }: { title: string; items: Array<{ label: string; color: string }> }) {
  return (
    <div style={{ display: "grid", gap: 6 }}>
      <div className="lt-chipf-label">{title}</div>
      <Legend items={items} />
    </div>
  );
}

/** A small bar chart: it shows how a chart uses the size from `ChartFrame` and the tooltip from chart code. */
function Bars({ size, replay }: { size: ElementSize; replay: number }) {
  const x = scaleBand(LANGUAGES.map((item) => item.label), [0, size.width]).paddingInner(0.3);
  const y = scaleLinear([0, Math.max(...LANGUAGES.map((item) => item.value))], [size.height - 20, 8]);
  return (
    <svg key={replay} width={size.width} height={size.height} role="img" aria-label="Files for each language">
      {LANGUAGES.map((item, index) => {
        const tip = <TooltipRows title={item.label} rows={[["Files", String(item.value)]]} />;
        return (
          <g key={item.label}>
            <rect
              x={x(item.label)}
              y={y(item.value)}
              width={x.bandwidth()}
              height={size.height - 20 - y(item.value)}
              rx={4}
              fill={seriesColor(index)}
              style={{ animation: "lt-fade-in var(--dur) var(--ease) both" }}
              onPointerMove={(event) => showTooltip(tip, event.clientX, event.clientY)}
              onPointerLeave={() => hideTooltip()}
            />
            <text x={(x(item.label) ?? 0) + x.bandwidth() / 2} y={size.height - 4} textAnchor="middle" fontSize={11} fill="var(--muted)">
              {item.label}
            </text>
          </g>
        );
      })}
    </svg>
  );
}

export function VizStories() {
  const motion = useMotion();
  const [replay, setReplay] = useState(0);
  const [count, setCount] = useState(1284);
  const [status, setStatus] = useState("all");
  const [kinds, setKinds] = useState<string[]>(["decision"]);
  const [drawer, setDrawer] = useState(true);
  const help = useTooltip(<TooltipRows title="Keyboard tooltip" note="Focus opens it. Escape closes it." />);

  const setMotion = (on: boolean) => {
    window.localStorage.setItem(MOTION_STORAGE_KEY, on ? "on" : "off");
    window.dispatchEvent(new Event(MOTION_EVENT));
  };

  return (
    <div style={{ position: "relative", zIndex: 1, height: "100vh", overflow: "auto" }}>
      <main className="lt-page lt-stack" style={{ maxWidth: 1180, margin: "0 auto", padding: 24 }}>
        <header style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 12 }}>
          <h1 style={{ margin: 0, flex: 1, fontSize: 24 }}>Viz components</h1>
          <span className="lt-chip lt-chip--mono">motion: {motion.enabled ? "on" : "off"}</span>
          <button type="button" className="lt-btn" onClick={() => setMotion(!motion.enabled)}>
            Turn motion {motion.enabled ? "off" : "on"}
          </button>
          <button type="button" className="lt-btn lt-btn--primary" onClick={() => setReplay((value) => value + 1)}>
            Replay
          </button>
        </header>

        <div key={replay} className="lt-stack lt-stagger">
          <Story title="KpiTile" note="Label, animated value, delta, now badge, sparkline, glow.">
            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(210px, 1fr))", gap: 12 }}>
              <KpiTile label="Symbols" value={18432} delta={1210} deltaLabel="vs M-03" now spark={TREND} />
              <KpiTile label="Dead code" value={37} delta={-12} deltaGood="down" deltaLabel="vs M-03" spark={FALLING} color={seriesColor(1)} />
              <KpiTile label="Coverage" value={0.82} format={formatPercent} delta={0} deltaLabel="vs M-03" color={seriesColor(2)} />
              <KpiTile label="Tokens saved" value={2_450_000} format={formatCompact} hint="in the last 7 days" color={seriesColor(3)} />
            </div>
          </Story>

          <Story title="AnimatedNumber" note="It counts from the value on screen to the new value.">
            <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 16 }}>
              <span style={{ fontSize: 32, fontWeight: 800 }}>
                <AnimatedNumber value={count} delta={count - 1284} deltaLabel="vs start" />
              </span>
              <button type="button" className="lt-btn" onClick={() => setCount((value) => value + 317)}>
                + 317
              </button>
              <button type="button" className="lt-btn" onClick={() => setCount((value) => Math.max(0, value - 540))}>
                − 540
              </button>
            </div>
          </Story>

          <Story title="Sparkline, ProgressRing, SegmentBar">
            <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 28 }}>
              <Sparkline data={TREND} ariaLabel="Notes for each week, rising" />
              <Sparkline data={FALLING} color={seriesColor(1)} area={false} ariaLabel="Open blockers for each week, falling" />
              <ProgressRing value={0.64} ariaLabel="Milestone progress: 64%">
                64%
              </ProgressRing>
              <ProgressRing segments={WORK} size={84} thickness={9} ariaLabel="Work packages">
                25
              </ProgressRing>
              <div style={{ flex: "1 1 260px" }}>
                <SegmentBar segments={WORK} legend ariaLabel="Work packages by status" />
              </div>
            </div>
          </Story>

          <Story title="ChartFrame" note="Title, legend, the size for the chart, loading and empty states.">
            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(280px, 1fr))", gap: 12 }}>
              <ChartFrame
                title="Files by language"
                subtitle="Pointer on a bar opens the tooltip"
                ariaLabel="Bar chart of the files for each language"
                legend={<Legend items={LANGUAGES.map((item, index) => ({ label: item.label, color: seriesColor(index) }))} />}
              >
                {(size) => <Bars size={size} replay={replay} />}
              </ChartFrame>
              <ChartFrame title="Loading" ariaLabel="A chart that loads" loading />
              <ChartFrame
                title="Empty"
                ariaLabel="A chart without data"
                empty
                emptyTitle="No snapshots yet"
                emptyHint="Ask the lead to close a milestone. The sidecar records a snapshot at each close."
              />
            </div>
          </Story>

          <Story title="ChipFilter" note="Single and multiple selection, with counts.">
            <ChipFilter
              label="Status"
              value={status}
              onChange={setStatus}
              allLabel="All"
              allCount={25}
              options={WORK.map((item) => ({ value: item.label.toLowerCase(), label: item.label, count: item.value, color: item.color }))}
            />
            <ChipFilter label="Kind" multiple value={kinds} onChange={setKinds} options={["decision", "gotcha", "pattern", "question"]} />
            <div className="lt-mono" style={{ color: "var(--muted)" }}>
              status = {status} · kinds = [{kinds.join(", ")}]
            </div>
          </Story>

          <Story title="Tooltip" note="One element for the app. It opens from the pointer and from the keyboard.">
            <div>
              <button type="button" className="lt-btn" {...help}>
                Focus or point here
              </button>
            </div>
          </Story>

          <Story title="DetailDrawer, EmptyState, Skeleton">
            <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(300px, 1fr))", gap: 12, alignItems: "start" }}>
              {drawer ? (
                <DetailDrawer
                  title="WP-12 · Shared visual components"
                  subtitle="M-04 · active"
                  ariaLabel="Work package details"
                  onClose={() => setDrawer(false)}
                  tabs={[
                    { id: "summary", label: "Summary", content: <p style={{ margin: 0 }}>The page stays usable while the drawer is open. Escape closes it.</p> },
                    { id: "evidence", label: "Evidence", content: <Skeleton lines={4} label="Loading the evidence" /> },
                    { id: "notes", label: "Notes", content: <EmptyState compact title="No notes" hint="Ask the lead to record a decision for this package." /> },
                  ]}
                  footer={
                    <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setDrawer(false)}>
                      Close
                    </button>
                  }
                />
              ) : (
                <div>
                  <button type="button" className="lt-btn" onClick={() => setDrawer(true)}>
                    Open the drawer
                  </button>
                </div>
              )}
              <div className="lt-card lt-card--flat">
                <EmptyState
                  illustration={<Sparkline data={[1, 1, 1, 1]} color="var(--dim)" area={false} />}
                  title="No dream runs yet"
                  hint="Ask the lead to run a dream cycle. The result shows here."
                  action={<button type="button" className="lt-btn">Copy the prompt</button>}
                />
              </div>
              <div style={{ display: "grid", gap: 12 }}>
                <Skeleton lines={3} />
                <div style={{ display: "flex", gap: 12, alignItems: "center" }}>
                  <Skeleton variant="circle" />
                  <div style={{ flex: 1 }}>
                    <Skeleton variant="block" height={56} />
                  </div>
                </div>
              </div>
            </div>
          </Story>

          <Story title="Palette" note="CSS variables in global.css, TypeScript map in Viz/palette.ts.">
            <Swatches title="Series" items={Array.from({ length: 10 }, (_, index) => ({ label: `series-${index + 1}`, color: seriesColor(index) }))} />
            <Swatches title="Status" items={STATUSES.map((name) => ({ label: name, color: statusColor(name) }))} />
            <Swatches title="Actor" items={ACTORS.map((name) => ({ label: name, color: actorColor(name) }))} />
          </Story>
        </div>
      </main>
      <TooltipLayer />
    </div>
  );
}
