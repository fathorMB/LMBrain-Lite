import "./PerformanceView.css";
import { useMemo, useState } from "react";
import { getPerfData } from "../../lib/commands";
import { useAsyncResource } from "../../hooks/useAsyncResource";
import { useWorkspace } from "../../hooks/useWorkspace";
import { RefreshButton } from "../RefreshButton";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile, Skeleton } from "../Viz";
import { BudgetCard, HistoryList, TriangleBudgets } from "./PerfParts";
import { STATE_OVER, buildSeries, filterSeries, perfTotals, sortedHistory, unitOf, viewsOf } from "./model";

/** Performance (#81): the budgets of budgets.json and the measured values over the milestones. Read-only. */
export function PerformanceView() {
  const { state } = useWorkspace();
  const gamedev = state.currentWorkspace?.profile === "gamedev";
  const { data, loading, error, refresh } = useAsyncResource(getPerfData, [], { enabled: gamedev });
  const [view, setView] = useState<string>(CHIP_ALL);
  const [budgetState, setBudgetState] = useState<string>(CHIP_ALL);

  const series = useMemo(() => (data ? buildSeries(data) : []), [data]);
  const shown = useMemo(() => filterSeries(series, view, budgetState), [series, view, budgetState]);

  if (!gamedev) return null;

  const header = (
    <header className="lt-perf-head">
      <div className="lt-perf-notice">
        <Icon name="performance" size={14} />
        <span>
          Read-only. The lead records each value with <code>lite_perf_record</code> and changes a budget with <code>lite_perf_budget_set</code>.
          {data?.reference_machine ? (
            <>
              {" "}
              Reference machine: <b>{data.reference_machine}</b>.
            </>
          ) : null}
        </span>
      </div>
      <RefreshButton loading={loading} onClick={() => void refresh()} />
    </header>
  );

  if (!data) {
    return (
      <div className="lt-perf">
        {header}
        {error ? (
          <div role="alert" className="lt-critbox">
            {error}
          </div>
        ) : (
          <Skeleton variant="block" height={160} label="Loading performance data" />
        )}
      </div>
    );
  }

  const problems = data.problems.length > 0 && (
    <div className="lt-warnbox" role="status">
      <Icon name="warning" size={14} />
      <ul className="lt-perf-problems">
        {data.problems.map((problem) => (
          <li key={problem}>{problem}</li>
        ))}
      </ul>
    </div>
  );

  if (data.budgets.length === 0 && data.measurements.length === 0 && Object.keys(data.triangle_budgets).length === 0) {
    return (
      <div className="lt-perf">
        {header}
        {error && (
          <div role="alert" className="lt-critbox">
            {error}
          </div>
        )}
        {problems}
        <EmptyState
          illustration={<Icon name="performance" size={28} />}
          title="No performance budgets yet"
          hint={
            <>
              Ask the lead to set the budgets with <code>lite_perf_budget_set</code> and to measure the views of <code>look/shots.json</code> with the <code>perf-measure</code> skill. The budgets,
              the trends and the values over budget show up here.
            </>
          }
        />
      </div>
    );
  }

  const totals = perfTotals(data, series);
  const views = viewsOf(series);
  const counts = (value: string) => filterSeries(series, value, CHIP_ALL).filter((item) => item.lines.length > 0).length;

  return (
    <div className="lt-perf">
      {header}
      {error && (
        <div role="alert" className="lt-critbox">
          {error}
        </div>
      )}
      {problems}

      <div className="lt-perf-kpis lt-stagger">
        <KpiTile label="Budgets" value={totals.budgets} hint="in budgets.json" />
        <KpiTile label="Over budget" value={totals.overNow} color={totals.overNow ? "var(--crit)" : "var(--good)"} hint="latest value of a view" />
        <KpiTile label="Measurements" value={totals.measurements} color="var(--violet)" hint={`in ${new Set(data.measurements.map((item) => item.milestone)).size} milestones`} />
        <KpiTile label="Budget changes" value={totals.changes} color="var(--warn)" hint="each with a reason" />
      </div>

      <div className="lt-perf-filters">
        {views.length > 0 && <ChipFilter label="View" value={view} onChange={setView} allLabel="All" options={views.map((value) => ({ value, count: counts(value) }))} />}
        <ChipFilter label="State" value={budgetState} onChange={setBudgetState} allLabel="All" allCount={series.length} options={[{ value: STATE_OVER, label: "Over budget", count: series.filter((item) => item.overNow).length }]} />
      </div>

      {shown.length === 0 ? (
        <EmptyState compact title="No budget matches these filters" hint="Clear a chip to see more." />
      ) : (
        <div className="lt-perf-grid lt-stagger">
          {shown.map((item) => (
            <BudgetCard key={item.id} series={item} />
          ))}
        </div>
      )}

      <div className="lt-perf-side">
        <section className="lt-perf-panel" aria-label="Budget history">
          <div className="lt-perf-label">Budget history</div>
          <HistoryList changes={sortedHistory(data.history)} unitOf={unitOf} />
        </section>
        <section className="lt-perf-panel" aria-label="Triangle budgets">
          <div className="lt-perf-label">Triangles by asset class</div>
          <TriangleBudgets budgets={data.triangle_budgets} />
        </section>
      </div>
    </div>
  );
}
