import type { WorkspaceCard, WorkspaceSummary } from "../../types";
import { Icon } from "../Shared/Icon";
import { Pill } from "../Shared/Card";
import { AnimatedNumber, DeltaChip, EmptyState, ProgressRing, SegmentBar, Skeleton, actorColor, describeSegments, formatCompact, statusColor } from "../Viz";
import { activityTotal, cardHealth, healthLabel, milestoneSegments, relativeTime } from "./model";

export interface LivePreviewProps {
  summary: WorkspaceSummary;
  card: WorkspaceCard | undefined;
  loading: boolean;
  onOpen: () => void;
}

const TASK_MARK = { done: "✓", open: "○", blocked: "!", dropped: "–" } as const;

/**
 * The right pane of the launch screen for the selected card: the active
 * milestone and its tasks, the last log lines, the open diagnostics and the
 * last code snapshot. The key on the root plays the entry animation again
 * for each new selection.
 */
export function LivePreview({ summary, card, loading, onOpen }: LivePreviewProps) {
  const health = cardHealth(summary, card);
  const milestone = card?.active_milestone ?? null;
  const segments = milestoneSegments(card);
  const code = card?.code ?? null;

  return (
    <div className="lt-live lt-stagger" key={summary.path}>
      <div className="lt-live-head">
        <div style={{ minWidth: 0 }}>
          <div className="lt-eyebrow lt-mono lt-live-path" title={summary.path}>
            {summary.path}
          </div>
          <h2>{summary.name}</h2>
          <div className="lt-live-tags">
            <Pill kind={health === "ok" ? "good" : health === "warn" ? "warn" : "neutral"}>{healthLabel(health, card)}</Pill>
            {(card?.branch ?? summary.branch) && (
              <span className="lt-wscard-branch">
                <Icon name="branch" size={11} />
                {card?.branch ?? summary.branch}
              </span>
            )}
            {card?.is_clean === false && <span className="lt-wscard-clean lt-wscard-clean--dirty">dirty</span>}
            {card?.is_clean === true && <span className="lt-wscard-clean">clean</span>}
            {card?.profile === "gamedev" && <Pill kind="neutral">{`gamedev · ${card.engine || "custom"}`}</Pill>}
          </div>
        </div>
      </div>

      {loading && !card ? (
        <div className="lt-live-section">
          <Skeleton lines={4} label={`Reading ${summary.name}`} />
        </div>
      ) : card && !card.exists ? (
        <EmptyState compact title="This folder is not there any more" hint="It was moved or deleted. Remove it from the recent list, or choose its new place." />
      ) : card && !card.has_kit ? (
        <EmptyState compact title="No project brain yet" hint="Open the folder to initialise the LMBrain Lite kit. Nothing is written until you confirm." />
      ) : (
        <>
          <section className="lt-live-section" aria-label="Active milestone">
            <div className="lt-live-label">Active milestone</div>
            {milestone ? (
              <div className="lt-live-milestone">
                <ProgressRing size={74} thickness={8} segments={segments} total={Math.max(milestone.total, 1)} ariaLabel={`${milestone.id} progress`}>
                  <span className="lt-live-pct">
                    <AnimatedNumber value={Math.round(milestone.progress * 100)} initial={0} />%
                  </span>
                </ProgressRing>
                <div style={{ minWidth: 0, flex: 1 }}>
                  <div className="lt-live-mtitle">
                    <b>{milestone.id}</b> {milestone.title}
                  </div>
                  <SegmentBar segments={segments} ariaLabel={`Tasks of ${milestone.id}: ${describeSegments(segments)}`} />
                  <ul className="lt-live-tasks">
                    {milestone.tasks.slice(0, 6).map((task) => (
                      <li key={task.id} className={`lt-live-task lt-live-task--${task.state}`}>
                        <span className="lt-live-task-mark" aria-label={task.state} style={{ color: statusColor(task.state === "open" ? "active" : task.state) }}>
                          {TASK_MARK[task.state]}
                        </span>
                        <span className="lt-mono lt-dim">{task.id}</span>
                        <span className="lt-live-task-title">{task.state === "dropped" ? <del>{task.title}</del> : task.title}</span>
                      </li>
                    ))}
                    {milestone.tasks.length > 6 && <li className="lt-dim lt-live-more">+{milestone.tasks.length - 6} more</li>}
                  </ul>
                </div>
              </div>
            ) : (
              <div className="lt-dim lt-live-none">No milestone is active. Ask the lead to start the next approved one.</div>
            )}
          </section>

          <section className="lt-live-section" aria-label="Last log lines">
            <div className="lt-live-label">
              Log <span className="lt-dim">· {activityTotal(card)} lines in 14 days</span>
            </div>
            {card && card.recent_log.length > 0 ? (
              <ol className="lt-live-log">
                {card.recent_log.map((entry, index) => (
                  <li key={`${entry.timestamp}-${index}`}>
                    <span className="lt-live-log-when lt-mono">{relativeTime(entry.timestamp)}</span>
                    <span className="lt-live-log-by" style={{ color: actorColor(entry.by) }}>
                      {entry.by}
                    </span>
                    <span className="lt-live-log-msg">{entry.message}</span>
                  </li>
                ))}
              </ol>
            ) : (
              <div className="lt-dim lt-live-none">The log is empty. The lead writes a line for each action.</div>
            )}
          </section>

          {card && card.diagnostics.length > 0 && (
            <section className="lt-live-section" aria-label="Open diagnostics">
              <div className="lt-live-label">Diagnostics</div>
              <ul className="lt-live-diags">
                {card.diagnostics.slice(0, 3).map((diagnostic) => (
                  <li key={diagnostic.id}>
                    <Pill kind={diagnostic.severity === "error" ? "crit" : "warn"}>{diagnostic.severity}</Pill>
                    <span className="lt-muted">{diagnostic.message}</span>
                  </li>
                ))}
              </ul>
            </section>
          )}

          {code && (
            <section className="lt-live-section lt-live-code" aria-label="Code analysis">
              <Icon name="code_analysis" size={16} />
              <div>
                <div className="lt-live-label" style={{ margin: 0 }}>
                  Code analysis · {code.milestone ?? "current"}
                </div>
                <div className="lt-live-code-figure">
                  <AnimatedNumber value={code.totals.prod_code} initial={0} format={formatCompact} /> lines
                  {card?.code_lines_added !== null && card?.code_lines_added !== undefined && (
                    <DeltaChip value={card.code_lines_added} label={`in ${code.milestone ?? "the snapshot"}`} good="none" format={formatCompact} />
                  )}
                  <span className="lt-dim"> · {code.totals.tests} tests</span>
                </div>
              </div>
            </section>
          )}
        </>
      )}

      <div className="lt-picker-foot">
        <button type="button" className="lt-btn lt-btn--primary" onClick={onOpen}>
          <Icon name="arrow" size={14} />
          Open {summary.name}
        </button>
        <span className="lt-dim">opened {summary.last_opened}</span>
      </div>
    </div>
  );
}

/** The launch screen with no recent workspace: what LMBrain Lite does, in three steps. */
export function FirstRun({ onChoose }: { onChoose: () => void }) {
  const steps: Array<{ icon: string; title: string; text: string; color: string }> = [
    { icon: "folder", title: "Open a repository", text: "Choose the folder of a project. It is read on this computer, never uploaded.", color: actorColor("lead") },
    { icon: "plus", title: "Initialise the kit", text: "LMBrain Lite writes .lmbrain-lite/: the project brain with milestones, log and knowledge.", color: actorColor("sub:x") },
    { icon: "play", title: "Start the lead", text: "Run Claude Code or Codex in your terminal at the project root. The lead reads the brain and works through the milestones.", color: actorColor("operator") },
  ];
  return (
    <div className="lt-firstrun">
      <EmptyState
        illustration={
          <svg width="132" height="86" viewBox="0 0 132 86" className="lt-firstrun-art">
            <path d="M66 6 L98 24 V60 L66 78 L34 60 V24 Z" className="lt-firstrun-hex" />
            <path d="M66 6 V78 M34 24 L98 60 M98 24 L34 60" className="lt-firstrun-lines" />
            <circle cx="66" cy="42" r="7" className="lt-firstrun-core" />
            <circle cx="16" cy="30" r="3" className="lt-firstrun-dot" />
            <circle cx="116" cy="56" r="3" className="lt-firstrun-dot" />
            <circle cx="112" cy="18" r="2" className="lt-firstrun-dot" />
          </svg>
        }
        title="A project brain beside your code"
        hint="LMBrain Lite keeps the plan, the log and the knowledge of a project in the repository, and shows you what the agent does."
        action={
          <button type="button" className="lt-btn lt-btn--primary" onClick={onChoose}>
            <Icon name="folder" size={15} />
            Choose repository folder…
          </button>
        }
      />
      <ol className="lt-firstrun-steps lt-stagger">
        {steps.map((step, index) => (
          <li key={step.title} style={{ ["--step" as string]: step.color }}>
            <span className="lt-firstrun-n">{index + 1}</span>
            <Icon name={step.icon} size={16} />
            <div>
              <b>{step.title}</b>
              <p>{step.text}</p>
            </div>
          </li>
        ))}
      </ol>
    </div>
  );
}
