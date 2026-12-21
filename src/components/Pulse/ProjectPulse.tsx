import { useWorkspace } from "../../hooks/useWorkspace";
import { useMcpStatus } from "../../hooks/useMcpStatus";
import { AnimatedNumber, Skeleton } from "../Viz";
import { KitMigrationCard } from "./KitMigrationCard";
import { VisualReviewCard } from "./VisualReviewCard";
import { PeersCard } from "./PeersCard";
import { TakeoverCard } from "./TakeoverCard";
import { CodeIndexChip } from "../CodeIndex/CodeIndexCard";
import { CodePulseCard } from "../CodeAnalysis/CodeLinks";
import { setCodeAnalysisTarget } from "../CodeAnalysis/target";
import { setRoadmapTarget } from "../Roadmap/target";
import { ActivityStrip, BlockedBand, HealthStrip, LogFeed, McpLive, MilestoneHero, NoteCard, UpNext } from "./PulseSections";
import { entryKey, firstProposed, upNext } from "./model";
import { usePulseActivity } from "./usePulseActivity";
import "./pulse.css";

/** Pulse: a live view of the project. It follows the digest, which the watcher reloads when the brain changes. */
export function ProjectPulse() {
  const { state, approveMilestone, navigateTo } = useWorkspace();
  const pulse = state.pulseData;
  // All the recent lines, not only the newest: a correction can change the text of an older line.
  const revision = pulse ? `${pulse.recent_log.map(entryKey).join("\n")}|${pulse.done_tasks}|${pulse.total_tasks}` : "";
  const activity = usePulseActivity(revision);
  const { status: mcpStatus, now: mcpNow } = useMcpStatus();

  if (!pulse) {
    return (
      <div className="lt-pulse">
        <Skeleton variant="block" height={220} label="Loading the project pulse" />
      </div>
    );
  }

  // The deeper log when it is there; the digest's recent log until then.
  const log = activity.log.length > 0 ? activity.log : pulse.recent_log;
  const openTask = (milestone: string, task: string | null) => {
    setRoadmapTarget(milestone, task);
    navigateTo("roadmap");
  };
  const proposed = firstProposed(pulse.milestones);
  const activeMilestones = pulse.active_milestones ?? (pulse.active_milestone ? [pulse.active_milestone] : []);
  const workMilestones = [...activeMilestones, ...(pulse.review_milestones ?? [])];

  return (
    <div className="lt-pulse lt-stack">
      <BlockedBand tasks={pulse.blocked_tasks} log={log} onOpen={(task) => openTask(task.milestone_id, task.task_id)} />

      <header className="lt-pulse-head">
        <div className="lt-pulse-overall">
          <div className="lt-eyebrow">{pulse.project} · overall</div>
          <div className="lt-pulse-overall-row">
            <span className="lt-pulse-overall-n">
              <AnimatedNumber value={Math.round(pulse.progress * 100)} initial={0} />
              <small>%</small>
            </span>
            <span className="lt-dim">
              {pulse.done_tasks}/{pulse.total_tasks} tasks · {pulse.milestones.length} milestone{pulse.milestones.length === 1 ? "" : "s"}
            </span>
          </div>
        </div>
        <div className="lt-pulse-head-right">
          <ActivityStrip days={activity.days} onOpen={() => navigateTo("insights")} />
          <McpLive status={mcpStatus} now={mcpNow} onOpen={() => navigateTo("mcp")} />
        </div>
      </header>

      <KitMigrationCard />
      <PeersCard
        onSettings={() => {
          window.history.replaceState(null, "", `${window.location.pathname}${window.location.search}#settings/peering`);
          navigateTo("settings");
        }}
      />
      <VisualReviewCard />
      <TakeoverCard />
      <CodeIndexChip onOpen={() => navigateTo("environment")} />
      <CodePulseCard
        onOpen={(milestone) => {
          setCodeAnalysisTarget(milestone);
          navigateTo("code-analysis");
        }}
      />

      <div className="lt-pulse-top">
        <div className="lt-stack">
          {workMilestones.length > 0 ? workMilestones.map((milestone) => (
            <MilestoneHero key={milestone.id} milestone={milestone} log={log} onOpenTask={openTask} />
          )) : <MilestoneHero milestone={null} log={log} onOpenTask={openTask} />}
        </div>
        <div className="lt-pulse-side lt-stagger">
          <NoteCard note={pulse.note} />
          <UpNext queue={upNext(pulse.milestones)} proposed={proposed} onApprove={(id) => void approveMilestone(id)} onOpen={(id) => openTask(id, null)} />
        </div>
      </div>

      <div className="lt-pulse-bottom">
        <LogFeed entries={pulse.recent_log} onOpenRoadmap={() => navigateTo("roadmap")} />
        <HealthStrip diagnostics={pulse.diagnostics} />
      </div>
    </div>
  );
}
