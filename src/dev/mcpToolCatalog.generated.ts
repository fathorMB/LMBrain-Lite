// ─── Generated from lmbrain-mcp/src/registry.rs ───
// DO NOT EDIT DIRECTLY. Run `cargo test --test export_types -- --ignored` to regenerate.

import type { McpToolEntry } from "../types";

export const MOCK_MCP_TOOL_CATALOG: McpToolEntry[] = [
  {
    "name": "lite_digest",
    "category": "Lite",
    "description": "Read this first. One compact view of the project: milestones with progress, the active milestone with its tasks, open and blocked tasks, the latest log lines, the agent note, and diagnostics. Read-only."
  },
  {
    "name": "lite_memory_list",
    "category": "Memory",
    "description": "List project memory about inspected external repositories. Read-only; active records are returned by default."
  },
  {
    "name": "lite_memory_get",
    "category": "Memory",
    "description": "Read a complete project memory record, including encounters and Markdown body. Read-only."
  },
  {
    "name": "lite_memory_remember",
    "category": "Memory",
    "description": "Create or update evidence-backed memory about an external local Git repository. The repository is only read; sub-agents must report observations to the lead."
  },
  {
    "name": "lite_memory_archive",
    "category": "Memory",
    "description": "Archive a project memory while preserving its provenance. The external repository is never modified."
  },
  {
    "name": "lite_roadmap",
    "category": "Lite",
    "description": "Read every milestone with its full task list and any parse diagnostics. Read-only."
  },
  {
    "name": "lite_log_read",
    "category": "Lite",
    "description": "Read the newest log lines (default 20). Read-only."
  },
  {
    "name": "lite_milestone_create",
    "category": "Lite",
    "description": "Create a milestone in status `proposed` with its task list, then regenerate ROADMAP.md and log the action. The operator must approve it in the app before work starts."
  },
  {
    "name": "lite_milestone_status",
    "category": "Lite",
    "description": "Move a milestone between statuses (proposed, approved, active, done, dropped). Agents may do approved->active, active->done, and drop or reopen. Only `by: operator` may set `approved`."
  },
  {
    "name": "lite_code_snapshot",
    "category": "Lite",
    "description": "Compute the code analysis snapshot of the workspace and keep it in .lmbrain-lite/codebase/. The snapshot has the lines by language and category, the tests, the areas of codebase/areas.json, the git churn and change coupling, the dependencies, and the quality data of the tokensave index if there is one. With `milestone`, the snapshot is also kept as the record of that milestone. A milestone that goes to `done` gets its snapshot automatically. With `rebuild_history: true`, the tool makes no new snapshot: it recreates the snapshots of the past milestones from the `commit` lines of the kit log, and gives all the snapshots the areas of the current area map."
  },
  {
    "name": "lite_code_metric_set",
    "category": "Lite",
    "description": "Set a custom metric of the code analysis: a figure that the sidecar cannot compute, for example a benchmark result or a bundle size. The metric is kept in .lmbrain-lite/codebase/metrics.json and each new snapshot records its value. Set `value` to null to remove the metric."
  },
  {
    "name": "lite_code_note_set",
    "category": "Lite",
    "description": "Write the notes of the lead for a code snapshot: 1 to 12 steps that tell the operator what the figures mean. Each step points to a place of the code analysis page. The new notes replace the old ones. With `milestone`, the notes are for the snapshot of that milestone. With no milestone, they are for the current snapshot."
  },
  {
    "name": "lite_milestones_reorder",
    "category": "Lite",
    "description": "Set milestone priorities: the listed ids come first in the given order, the rest keep their relative order after them."
  },
  {
    "name": "lite_task_add",
    "category": "Lite",
    "description": "Append one task to a milestone. Returns the new task with its id."
  },
  {
    "name": "lite_task_set",
    "category": "Lite",
    "description": "Set a task to `open`, `done`, or `blocked` (blocked needs a reason). Writes the milestone file and one log line together."
  },
  {
    "name": "lite_log",
    "category": "Lite",
    "description": "Append one free line to LOG.md: what was done, a decision, a finding. Keep it to one sentence."
  },
  {
    "name": "lite_note_set",
    "category": "Lite",
    "description": "Replace the short agent note shown on the Pulse page (max 2000 characters). Supports Markdown, rendered on Pulse. Use it for one thing the operator should know right now. Clearing requires an explicit empty text string; omission or non-string text is an error."
  },
  {
    "name": "dream_capture",
    "category": "Dream",
    "description": "Only after an explicit operator invitation to a bounded dreaming session: capture one grounded, tentative technical- or design-debt observation. It never creates a milestone or task."
  },
  {
    "name": "lmbrain_feedback_record",
    "category": "Feedback",
    "description": "Record one problem of LMBrain Lite itself (the kit, the app or this MCP server) with its evidence, in the kit feedback report. Use it at once when a lite_* or lmbrain_* tool fails for a correct call or gives a wrong result, when a kit document is wrong, missing or contradicts the tools, when a diagnostic is wrong, or when the workflow of the kit makes a step hard. Not for problems of the project code. It never changes the project state; name the new note in your report to the operator."
  },
  {
    "name": "lmbrain_feedback_report",
    "category": "Feedback",
    "description": "Read-only parsed kit feedback report with typed notes, resolution events, and counts."
  },
  {
    "name": "lmbrain_feedback_resolve",
    "category": "Feedback",
    "description": "Append one lifecycle event to an existing kit feedback note: kind=resolved retires it against a release; kind=reconfirmed records it still reproduces."
  },
  {
    "name": "harness_config_get",
    "category": "Environment",
    "description": "Read and validate project harness intent (.lmbrain-lite/HARNESSES.json). A missing manifest is reported as unconfigured."
  },
  {
    "name": "harness_config_validate",
    "category": "Environment",
    "description": "Validate a complete candidate harness manifest without writing it."
  },
  {
    "name": "harness_config_set",
    "category": "Environment",
    "description": "Atomically replace the harness manifest after strict validation. Approval and materialization are separate digest-bound actions."
  },
  {
    "name": "harness_approval_status",
    "category": "Environment",
    "description": "Read the machine-local approval state of the harness manifest. Read-only."
  },
  {
    "name": "harness_manifest_approve",
    "category": "Environment",
    "description": "Approve the exact previewed harness manifest digest for this workspace."
  },
  {
    "name": "harness_approval_revoke",
    "category": "Environment",
    "description": "Revoke this workspace's harness manifest approval. Idempotent and audited."
  },
  {
    "name": "harness_plan_preview",
    "category": "Environment",
    "description": "Preview the native host files the approved manifest would write. Read-only."
  },
  {
    "name": "harness_config_apply",
    "category": "Environment",
    "description": "Materialize the approved harness manifest into native host files. Requires the approved digest."
  },
  {
    "name": "harness_drift_status",
    "category": "Environment",
    "description": "Compare applied native-file hashes against disk and report drift. Read-only."
  }
];
