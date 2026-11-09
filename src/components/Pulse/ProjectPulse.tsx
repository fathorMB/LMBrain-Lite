import { AgentNote } from "./AgentNote";
import { useWorkspace } from "../../hooks/useWorkspace";
import { Card, Empty, Eyebrow, Pill, ProgressBar } from "../Shared/Card";
import { LogList, TaskList } from "../Shared/ProjectBits";
import { Icon } from "../Shared/Icon";
import { KitMigrationCard } from "./KitMigrationCard";
import { TakeoverCard } from "./TakeoverCard";
import { CodeIndexChip } from "../CodeIndex/CodeIndexCard";
import { CodePulseCard } from "../CodeAnalysis/CodeLinks";
import { setCodeAnalysisTarget } from "../CodeAnalysis/target";

export function ProjectPulse() {
  const { state, approveMilestone, navigateTo } = useWorkspace();
  const pulse = state.pulseData;

  if (!pulse) {
    return <Empty>Loading the project pulse…</Empty>;
  }

  const active = pulse.active_milestone;
  const next = pulse.next_milestone;
  const openTasks = active ? active.tasks.filter((t) => t.state === "open") : [];
  const errors = pulse.diagnostics.filter((d) => d.severity === "error");
  const warnings = pulse.diagnostics.filter((d) => d.severity === "warning");

  return (
    <div className="lt-stack">
      <KitMigrationCard />
      <TakeoverCard />
      <CodeIndexChip onOpen={() => navigateTo("environment")} />
      <CodePulseCard
        onOpen={(milestone) => {
          setCodeAnalysisTarget(milestone);
          navigateTo("code-analysis");
        }}
      />
      <div className="lt-grid lt-g3">
        <Card accent active={Boolean(active)}>
          <Eyebrow>Active milestone</Eyebrow>
          {active ? (
            <>
              <div style={{ display: "flex", alignItems: "baseline", gap: 10 }}>
                <span className="lt-id">{active.id}</span>
                <h3 style={{ fontSize: 19 }}>{active.title}</h3>
              </div>
              {active.outcome && (
                <p className="lt-muted" style={{ margin: "4px 0 14px", fontSize: 13 }}>
                  {active.outcome}
                </p>
              )}
              <div style={{ display: "flex", alignItems: "flex-end", gap: 16 }}>
                <div className="lt-big">
                  {Math.round(active.progress * 100)}
                  <small>%</small>
                </div>
                <div style={{ flex: 1 }}>
                  <ProgressBar value={active.progress} />
                  <div className="lt-dim lt-mono" style={{ fontSize: 11.5, marginTop: 6 }}>
                    {active.done}/{active.total} done · {active.blocked} blocked · {active.total - active.done - active.blocked} open
                  </div>
                </div>
              </div>
            </>
          ) : (
            <Empty>Nothing active. Approve a milestone and ask the agent to start it.</Empty>
          )}
        </Card>

        <Card>
          <Eyebrow>Agent note</Eyebrow>
          {pulse.note ? (
            <AgentNote note={pulse.note} />
          ) : (
            <Empty>No note. The agent writes one here when you need to know something.</Empty>
          )}
        </Card>

        <Card>
          <Eyebrow>Up next</Eyebrow>
          {next ? (
            <>
              <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                <span className="lt-id">{next.id}</span>
                <Pill kind={next.status}>{next.status}</Pill>
              </div>
              <h3 style={{ marginTop: 8 }}>{next.title}</h3>
              <div className="lt-dim" style={{ fontSize: 12.5, margin: "4px 0 12px" }}>
                {next.total} task{next.total === 1 ? "" : "s"}
              </div>
              {next.status === "proposed" ? (
                <button type="button" className="lt-btn lt-btn--primary" onClick={() => void approveMilestone(next.id)}>
                  <Icon name="check" size={14} />
                  Approve {next.id}
                </button>
              ) : (
                <div className="lt-dim" style={{ fontSize: 12 }}>
                  Approved, waiting for the agent to start it.
                </div>
              )}
            </>
          ) : (
            <Empty>No proposed milestones. Ask the agent for the next one.</Empty>
          )}
        </Card>
      </div>

      <div className="lt-grid lt-g21">
        <Card>
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
            <Eyebrow>Recent log</Eyebrow>
            <button type="button" className="lt-btn lt-btn--ghost" style={{ padding: "3px 8px", marginTop: -8 }} onClick={() => navigateTo("roadmap")}>
              Roadmap
              <Icon name="arrow" size={12} />
            </button>
          </div>
          <LogList entries={pulse.recent_log} empty="No log lines yet. The agent writes one per action." />
        </Card>
        <div className="lt-stack">
          <Card>
            <Eyebrow>Blocked</Eyebrow>
            <TaskList tasks={pulse.blocked_tasks} showMilestone empty="Nothing blocked." />
          </Card>
          <Card>
            <Eyebrow>Open in the active milestone</Eyebrow>
            <TaskList tasks={openTasks} milestoneId={active?.id ?? ""} showMilestone empty={active ? "All tasks are done or blocked." : "—"} />
          </Card>
          <Card>
            <Eyebrow>Diagnostics</Eyebrow>
            {pulse.diagnostics.length === 0 ? (
              <Empty>All clear.</Empty>
            ) : (
              <div className="lt-list">
                {[...errors, ...warnings, ...pulse.diagnostics.filter((d) => d.severity === "info")].map((d) => (
                  <div className="lt-item" key={d.id}>
                    <Pill kind={d.severity === "error" ? "crit" : d.severity === "warning" ? "warn" : "neutral"}>{d.severity}</Pill>
                    <div className="lt-item-grow">
                      <div className="lt-item-t">{d.message}</div>
                      <div className="lt-item-s">
                        {d.path ? `${d.path} · ` : ""}
                        {d.next_action}
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </Card>
        </div>
      </div>
    </div>
  );
}
