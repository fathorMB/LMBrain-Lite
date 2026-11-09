import type { LogEntry, Task, TaskRef } from "../../types";
import { Icon } from "./Icon";
import { Empty } from "./Card";

/** One task line: state box, id, title, and either the reason or the milestone id. */
export function TaskRow({ task, milestoneId, showMilestone }: { task: Task | TaskRef; milestoneId: string; showMilestone?: boolean }) {
  const id = "task_id" in task ? task.task_id : task.id;
  const cls = task.state === "done" ? "lt-task--done" : task.state === "blocked" ? "lt-task--blocked" : "";
  return (
    <div className={`lt-task ${cls}`} data-task={milestoneId ? `${milestoneId}/${id}` : undefined}>
      <span className="lt-box" aria-label={task.state}>
        {task.state === "done" && <Icon name="check" size={10} />}
        {task.state === "blocked" && <Icon name="bang" size={10} />}
      </span>
      <span className="lt-task-id">{id}</span>
      <span className="lt-task-title">{task.title}</span>
      {task.state === "blocked" && task.reason ? (
        <span className="lt-task-reason">{task.reason}</span>
      ) : showMilestone ? (
        <span className="lt-task-id">{milestoneId}</span>
      ) : (
        <span />
      )}
    </div>
  );
}

export function TaskList({ tasks, milestoneId, showMilestone, empty }: { tasks: Array<Task | TaskRef>; milestoneId?: string; showMilestone?: boolean; empty: string }) {
  if (tasks.length === 0) return <Empty>{empty}</Empty>;
  return (
    <div className="lt-tasks">
      {tasks.map((task) => {
        const mid = "milestone_id" in task ? task.milestone_id : (milestoneId ?? "");
        const id = "task_id" in task ? task.task_id : task.id;
        return <TaskRow key={`${mid}/${id}`} task={task} milestoneId={mid} showMilestone={showMilestone} />;
      })}
    </div>
  );
}

function byClass(by: string): string {
  if (by === "lead") return "lt-log-by--lead";
  if (by.startsWith("sub")) return "lt-log-by--sub";
  if (by === "operator") return "lt-log-by--op";
  return "";
}

function shortTime(timestamp: string): string {
  // "2026-09-04T11:52" -> "11:52"; keep the date when it is not today.
  const [date, time] = timestamp.split("T");
  if (!time) return timestamp;
  const today = new Date().toISOString().slice(0, 10);
  return date === today ? time.slice(0, 5) : `${date?.slice(5) ?? ""} ${time.slice(0, 5)}`;
}

export function LogList({ entries, empty }: { entries: LogEntry[]; empty: string }) {
  if (entries.length === 0) return <Empty>{empty}</Empty>;
  return (
    <div className="lt-log">
      {entries.map((entry, index) => (
        <div className="lt-log-row" key={`${entry.timestamp}-${index}`}>
          <span className="lt-log-t" title={entry.timestamp}>
            {shortTime(entry.timestamp)}
          </span>
          <span className={`lt-log-by ${byClass(entry.by)}`} title={entry.by}>
            {entry.by}
          </span>
          <span className="lt-log-tg" title={entry.target ?? ""}>
            {entry.target ?? "-"}
          </span>
          <span className="lt-log-msg">
            <b>{entry.kind}</b> · {entry.message}
          </span>
        </div>
      ))}
    </div>
  );
}
