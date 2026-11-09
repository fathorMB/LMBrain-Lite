// Dev-only kit feedback report (#45): open, resolved and reconfirmed notes,
// each severity, several categories and versions.
import type { KitFeedbackNote, KitFeedbackNoteStatus, KitFeedbackReport, KitFeedbackResolution } from "../types";

const note = (id: string, version: string, category: string, severity: string, timestamp: string, summary: string, observed: string, expected: string, impact: string, evidence: string, extra: Partial<KitFeedbackNote> = {}): KitFeedbackNote => ({
  id, timestamp, lmbrain_version: version, category, severity, summary, observed_behavior: observed, expected_behavior: expected, impact, evidence,
  workaround: null, suggested_improvement: null, related_note: null, actor: "lead", ...extra,
});

const NOTES: KitFeedbackNote[] = [
  note("KIT-NOTE-009", "1.0.0", "bug", "blocking", "2026-11-08T16:40", "lite_task_set refuses a task id with three digits",
    "lite_task_set with task_id T-100 returns: 'T-100' is not a task id (T-NN).", "The milestone template allows more than 99 tasks, so T-100 is a valid id.",
    "The lead cannot close the last task of M-12, so the milestone cannot be done.", "lite_task_set {\"milestone_id\":\"M-12\",\"task_id\":\"T-100\",\"state\":\"done\"}\n→ 'T-100' is not a task id (T-NN)",
    { workaround: "Edit the checkbox in milestones/M-12.md by hand and log the change.", suggested_improvement: "Accept T- followed by two or more digits." }),
  note("KIT-NOTE-008", "1.0.0", "documentation", "high", "2026-11-07T10:05", "AGENT.md names a tool that the server does not have",
    "The Delegation section tells to call lite_subagent_list, but tools/list has no such tool.", "The documents name only tools that exist.",
    "The lead lost time looking for the tool.", "AGENT.md, Delegation section; tools/list of lmbrain-lite-mcp 1.0.0", { related_note: "KIT-NOTE-004" }),
  note("KIT-NOTE-007", "1.0.0", "usability", "medium", "2026-11-06T14:20", "The code snapshot warning does not say which file is unmapped",
    "lite_milestone_status returns code_snapshot_warning: 3 unmapped files, with no names.", "The warning names the files, so the lead can add a pattern.",
    "The lead must call lite_code_snapshot again to see the names.", "lite_milestone_status M-11 → done", { suggested_improvement: "Add the first unmapped paths to the warning." }),
  note("KIT-NOTE-006", "0.2.3", "workflow", "medium", "2026-10-20T09:00", "The writing warnings repeat for each line of a long note",
    "A note of 12 lines gives 12 warnings for the same rule.", "One warning for each rule and field.", "The real warnings are hard to see.", "lite_note_set with a 12-line text"),
  note("KIT-NOTE-005", "0.2.3", "compatibility", "low", "2026-10-18T11:30", "Codex shows the tool list without the categories",
    "In Codex the tools are in one flat list.", "The categories help the lead to find a tool.", "Small: the lead finds the tools with the search.", "Codex 0.144, /tools"),
  note("KIT-NOTE-004", "0.2.1", "documentation", "high", "2026-09-28T15:00", "mcp/README.md lists the sub-agent tools after their removal",
    "The README still lists lite_subagent_request.", "The README matches the tools of the server.", "The lead tried to use a tool that is gone.", "mcp/README.md line 58"),
  note("KIT-NOTE-003", "0.2.1", "performance", "info", "2026-09-25T10:10", "lite_digest is slow on a log of 20 000 lines",
    "lite_digest takes 1.8 s on a log of 20 000 lines.", "The digest answers in less than 0.5 s.", "Each session starts 1.3 s later.", "LOG.md 20 412 lines, 3 runs: 1.7 s, 1.8 s, 1.8 s"),
  note("KIT-NOTE-002", "0.2.0", "bug", "high", "2026-09-10T08:45", "A milestone with a colon in the title cannot be parsed",
    "M-04 with the title 'Export: CSV' shows as malformed.", "A colon in a title is valid.", "The milestone disappears from the roadmap.", ".lmbrain-lite/milestones/M-04.md, title: Export: CSV"),
  note("KIT-NOTE-001", "0.2.0", "improvement", "low", "2026-09-02T17:00", "The bootstrap prompt could ask for the test command",
    "The bootstrap prompt does not ask the lead to record how to run the tests.", "The setup-and-run page has the test command from the first session.", "The lead looks for it again later.", "templates/lead-bootstrap-prompt.md"),
];

const RESOLUTIONS: KitFeedbackResolution[] = [
  { note_id: "KIT-NOTE-002", kind: "resolved", version: "0.2.1", reference: "#19", timestamp: "2026-09-20T10:00", actor: "lead" },
  { note_id: "KIT-NOTE-004", kind: "resolved", version: "1.0.0", reference: "#29", timestamp: "2026-11-05T09:00", actor: "lead" },
  { note_id: "KIT-NOTE-001", kind: "resolved", version: "0.2.3", reference: null, timestamp: "2026-10-15T12:00", actor: "operator" },
  { note_id: "KIT-NOTE-003", kind: "reconfirmed", version: "0.2.3", reference: null, timestamp: "2026-10-16T12:00", actor: "lead" },
  { note_id: "KIT-NOTE-003", kind: "reconfirmed", version: "1.0.0", reference: null, timestamp: "2026-11-06T12:00", actor: "lead" },
];

function statuses(): KitFeedbackNoteStatus[] {
  return NOTES.map((item) => {
    const events = RESOLUTIONS.filter((event) => event.note_id === item.id);
    const resolved = events.find((event) => event.kind === "resolved");
    return { note_id: item.id, status: resolved ? "resolved" : "open", resolved_in: resolved?.version ?? null, reconfirmed_in: events.filter((event) => event.kind === "reconfirmed").map((event) => event.version) };
  });
}

const count = (key: (item: KitFeedbackNote) => string) => NOTES.reduce<Record<string, number>>((all, item) => ({ ...all, [key(item)]: (all[key(item)] ?? 0) + 1 }), {});

/** `?mock&feedback=empty` shows a project with no kit feedback. */
export function feedbackFixture(): KitFeedbackReport {
  const empty = new URLSearchParams(window.location.search).get("feedback") === "empty";
  const noteStatuses = empty ? [] : statuses();
  const resolved = noteStatuses.filter((status) => status.status === "resolved").length;
  return {
    schema_version: "1",
    path: ".lmbrain-lite/reports/lmbrain-kit-feedback.md",
    updated: "2026-11-08",
    total: empty ? 0 : NOTES.length,
    open: empty ? 0 : NOTES.length - resolved,
    resolved,
    counts_by_category: empty ? {} : count((item) => item.category),
    counts_by_severity: empty ? {} : count((item) => item.severity),
    notes: empty ? [] : NOTES,
    resolutions: empty ? [] : RESOLUTIONS,
    note_statuses: noteStatuses,
  };
}
