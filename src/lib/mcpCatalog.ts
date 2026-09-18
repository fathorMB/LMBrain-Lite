/** Tools exposed by the bundled `lmbrain-lite-mcp` sidecar. Mirrors lmbrain-mcp/src/registry.rs. */
export interface McpToolEntry {
  name: string;
  category: "Lite" | "Memory" | "Dream" | "Feedback" | "Environment";
  description: string;
}

export const LMBRAIN_MCP_TOOLS: McpToolEntry[] = [
  { name: "lite_digest", category: "Lite", description: "Read first: milestones, active work, open and blocked tasks, latest log, note, diagnostics." },
  { name: "lite_roadmap", category: "Lite", description: "Every milestone with its full task list." },
  { name: "lite_log_read", category: "Lite", description: "Newest log lines." },
  { name: "lite_memory_list", category: "Memory", description: "List project memory about external repositories." },
  { name: "lite_memory_get", category: "Memory", description: "Read a complete project memory record." },
  { name: "lite_memory_remember", category: "Memory", description: "Create or update evidence-backed project memory." },
  { name: "lite_memory_archive", category: "Memory", description: "Archive a project memory while retaining provenance." },
  { name: "lite_milestone_create", category: "Lite", description: "New proposed milestone with tasks; regenerates ROADMAP.md." },
  { name: "lite_milestone_status", category: "Lite", description: "Move a milestone. `approved` is operator-only." },
  { name: "lite_milestones_reorder", category: "Lite", description: "Set milestone priorities." },
  { name: "lite_task_add", category: "Lite", description: "Append a task to a milestone." },
  { name: "lite_task_set", category: "Lite", description: "Set a task open, done, or blocked (with reason)." },
  { name: "lite_log", category: "Lite", description: "Append one log line." },
  { name: "lite_note_set", category: "Lite", description: "Replace the note shown on Pulse." },
  { name: "lite_subagent_request", category: "Lite", description: "Ask the operator to dispatch a sub-agent for one bounded job; the app picks the model from the tier." },
  { name: "lite_subagent_list", category: "Lite", description: "Read every sub-agent request, its state, and the operator's reason when declined." },
  { name: "dream_capture", category: "Dream", description: "Capture a tentative observation during an invited dreaming session." },
  { name: "lmbrain_feedback_record", category: "Feedback", description: "Append an evidence-backed note about LMBrain Lite itself." },
  { name: "lmbrain_feedback_report", category: "Feedback", description: "Read the kit feedback report." },
  { name: "lmbrain_feedback_resolve", category: "Feedback", description: "Resolve or reconfirm a feedback note." },
  { name: "harness_config_get", category: "Environment", description: "Read and validate HARNESSES.json." },
  { name: "harness_config_validate", category: "Environment", description: "Validate a candidate manifest without writing it." },
  { name: "harness_config_set", category: "Environment", description: "Replace the harness manifest after validation." },
  { name: "harness_approval_status", category: "Environment", description: "Machine-local approval state of the manifest." },
  { name: "harness_manifest_approve", category: "Environment", description: "Approve the exact manifest digest." },
  { name: "harness_approval_revoke", category: "Environment", description: "Revoke the approval." },
  { name: "harness_plan_preview", category: "Environment", description: "Preview the native host files the manifest would write." },
  { name: "harness_config_apply", category: "Environment", description: "Materialize the approved manifest into host files." },
  { name: "harness_drift_status", category: "Environment", description: "Report drift between applied files and disk." },
];
