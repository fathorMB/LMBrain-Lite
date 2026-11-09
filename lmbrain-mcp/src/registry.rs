//! Tool registry for the LMBrain Lite MCP sidecar.
//!
//! Files under `.lmbrain-lite/` stay the source of truth. Every `lite_*` tool
//! is a thin wrapper that keeps the milestone file, the log, and the generated
//! roadmap index aligned in one write.

use std::path::Path;

use serde_json::{json, Value};

use lmbrain_core::harness_environment::{
    apply_approved_harness_configuration, approve_harness_manifest,
    default_harness_approval_store_path, harness_approval_status, plan_harness_configuration,
    revoke_harness_approval,
};
use lmbrain_core::{
    archive_memory, build_digest, canonical_manifest_digest, capture_dream, list_memories,
    load_harness_manifest, log_append, log_read, milestone_create, milestone_set_status,
    milestones_reorder, note_set, parse_harness_manifest, read_kit_feedback, read_memory,
    read_roadmap, record_kit_feedback, record_kit_feedback_resolution, remember_project,
    set_harness_manifest, subagent_list, subagent_read, subagent_request, task_add, task_set,
    DreamCreateInput, HarnessManifestError, KitFeedbackInput, KitFeedbackResolutionInput,
    MemoryEvidence, MemoryRelationship, MemoryRememberInput, MemoryTrigger, MilestoneCreate,
    SubagentRequestInput, SubagentState, SubagentTier, TaskState, MILESTONE_STATUSES,
};
use lmbrain_core::writing::{check_text, TextKind, WritingWarning, PARAMETER_RULE};

/// Set by the app on every session it dispatches for a sub-agent request
/// (#17). The sidecar inherits it from the host and uses it to refuse a
/// second level of dispatch: a sub-agent cannot ask for sub-agents.
pub const SUBAGENT_SESSION_ENV: &str = "LMBRAIN_SUBAGENT";

/// One level only. The app enforces it through the environment it gives the
/// dispatched session; this is the check the tool makes against that value.
pub fn refuse_nested_dispatch(subagent_session: Option<&str>) -> Result<(), String> {
    match subagent_session.map(str::trim).filter(|value| !value.is_empty()) {
        Some(request) => Err(format!(
            "this session serves sub-agent request {request}; sub-agents cannot request sub-agents (one level only). Report to the lead instead."
        )),
        None => Ok(()),
    }
}

pub struct ToolSpec {
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub schema_fn: fn() -> Value,
    pub handler: fn(&Path, &Value) -> Result<Value, String>,
}

// ─── Parameter helpers ────────────────────────────────────────────

pub fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| format!("{key} missing"))
}

pub fn opt_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
}

pub fn opt_u64(args: &Value, key: &str) -> Option<u64> {
    args.get(key).and_then(Value::as_u64)
}

pub fn req_str_vec(args: &Value, key: &str) -> Result<Vec<String>, String> {
    serde_json::from_value(
        args.get(key)
            .cloned()
            .ok_or_else(|| format!("{key} missing"))?,
    )
    .map_err(|error| format!("{key} must be an array of strings: {error}"))
}

/// The `by` field names who acts: `lead`, `sub:<name>`, or `operator`.
fn by(args: &Value) -> &str {
    opt_str(args, "by").unwrap_or("lead")
}

pub fn text(value: Value) -> Value {
    json!({"content":[{"type":"text","text":value.to_string()}]})
}

fn candidate_manifest(args: &Value) -> Result<lmbrain_core::HarnessManifest, String> {
    let candidate = args.get("manifest").ok_or("manifest missing")?;
    parse_harness_manifest(&candidate.to_string()).map_err(|error| error.to_string())
}

fn mcp_server_command() -> Result<String, String> {
    std::env::current_exe()
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|error| format!("cannot resolve the MCP server executable: {error}"))
}

fn by_property() -> Value {
    json!({
        "type": "string",
        "description": "Who acts: `lead` (default), `sub:<name>` for a sub-agent, or `operator`.",
        "default": "lead"
    })
}

fn empty_schema() -> Value {
    json!({"type":"object","properties":{},"additionalProperties":false})
}

// ─── Tools ────────────────────────────────────────────────────────

pub static TOOLS: &[ToolSpec] = &[
    // Orientation
    ToolSpec {
        name: "lite_digest",
        category: "Lite",
        description: "Read this first. One compact view of the project: milestones with progress, the active milestone with its tasks, open and blocked tasks, the latest log lines, the agent note, and diagnostics. Read-only.",
        schema_fn: empty_schema,
        handler: |root, _args| Ok(text(json!(build_digest(root)))),
    },
    // Project memory. The lead owns mutations; any sub-agent can recall.
    ToolSpec {
        name: "lite_memory_list",
        category: "Memory",
        description: "List project memory about inspected external repositories. Read-only; active records are returned by default.",
        schema_fn: || json!({"type":"object","properties":{"query":{"type":"string"},"status":{"enum":["active","archived","all"]},"relationship":{"enum":["dependency","consumer","integration","upstream","sibling","tooling","reference","other"]},"tag":{"type":"string"},"limit":{"type":"integer","minimum":1,"maximum":200,"default":50}},"additionalProperties":false}),
        handler: |root,args| { let query=opt_str(args,"query").map(str::to_ascii_lowercase); let status=opt_str(args,"status").unwrap_or("active"); let relationship=opt_str(args,"relationship"); let tag=opt_str(args,"tag").map(str::to_ascii_lowercase); let limit=opt_u64(args,"limit").unwrap_or(50).min(200) as usize; let values=list_memories(root).into_iter().filter(|m| { (status=="all" || serde_json::to_string(&m.status).unwrap().trim_matches('"')==status) && relationship.map(|v|serde_json::to_string(&m.relationship).unwrap().trim_matches('"')==v).unwrap_or(true) && tag.as_ref().map(|v|m.tags.iter().any(|t|t.to_ascii_lowercase()==*v)).unwrap_or(true) && query.as_ref().map(|q|format!("{} {} {} {} {} {}",m.name,m.summary,m.relevance,m.tags.join(" "),m.remote_url.as_deref().unwrap_or(""),m.repository_path).to_ascii_lowercase().contains(q)).unwrap_or(true) }).take(limit).map(|m|lmbrain_core::ProjectMemorySummary::from(&m)).collect::<Vec<_>>(); Ok(text(json!(values))) },
    },
    ToolSpec {
        name: "lite_memory_get",
        category: "Memory",
        description: "Read a complete project memory record, including encounters and Markdown body. Read-only.",
        schema_fn: || json!({"type":"object","required":["memory_id"],"properties":{"memory_id":{"type":"string","pattern":"^MEM-[0-9]{3,}$"}},"additionalProperties":false}),
        handler: |root,args| read_memory(root,req_str(args,"memory_id")?).map(|m|text(json!(m))).map_err(|e|e.to_string()),
    },
    ToolSpec {
        name: "lite_memory_remember",
        category: "Memory",
        description: "Create or update evidence-backed memory about an external local Git repository. The repository is only read; sub-agents must report observations to the lead.",
        schema_fn: || json!({"type":"object","required":["repository_path","observation","evidence"],"properties":{"repository_path":{"type":"string"},"memory_id":{"type":["string","null"]},"relationship":{"enum":["dependency","consumer","integration","upstream","sibling","tooling","reference","other"]},"summary":{"type":"string"},"relevance":{"type":"string"},"observation":{"type":"string"},"evidence":{"type":"array","minItems":1,"items":{"type":"object","required":["path","note"],"properties":{"path":{"type":"string"},"note":{"type":"string"}},"additionalProperties":false}},"tags":{"type":"array","items":{"type":"string"}},"context":{"type":"string"},"trigger":{"enum":["explicit","autonomous"],"default":"explicit"},"by": by_property()},"additionalProperties":false}),
        handler: |root,args| { refuse_nested_dispatch(std::env::var(SUBAGENT_SESSION_ENV).ok().as_deref())?; let evidence:Vec<MemoryEvidence>=serde_json::from_value(args.get("evidence").cloned().ok_or("evidence missing")?).map_err(|e|format!("evidence invalid: {e}"))?; let relationship=opt_str(args,"relationship").map(|v|match v {"dependency"=>Ok(MemoryRelationship::Dependency),"consumer"=>Ok(MemoryRelationship::Consumer),"integration"=>Ok(MemoryRelationship::Integration),"upstream"=>Ok(MemoryRelationship::Upstream),"sibling"=>Ok(MemoryRelationship::Sibling),"tooling"=>Ok(MemoryRelationship::Tooling),"reference"=>Ok(MemoryRelationship::Reference),"other"=>Ok(MemoryRelationship::Other),_=>Err("relationship invalid")}).transpose()?; let trigger=match opt_str(args,"trigger").unwrap_or("explicit") {"explicit"=>MemoryTrigger::Explicit,"autonomous"=>MemoryTrigger::Autonomous,_=>return Err("trigger invalid".into())}; let tags=args.get("tags").map(|_|req_str_vec(args,"tags")).transpose()?.unwrap_or_default(); remember_project(root,MemoryRememberInput{repository_path:req_str(args,"repository_path")?.into(),memory_id:args.get("memory_id").and_then(Value::as_str).map(str::to_string),relationship,summary:opt_str(args,"summary").map(str::to_string),relevance:opt_str(args,"relevance").map(str::to_string),observation:req_str(args,"observation")?.into(),evidence,tags,context:opt_str(args,"context").map(str::to_string),trigger,by:by(args).into()}).map(|m|text(json!(m))).map_err(|e|e.to_string()) },
    },
    ToolSpec {
        name: "lite_memory_archive",
        category: "Memory",
        description: "Archive a project memory while preserving its provenance. The external repository is never modified.",
        schema_fn: || json!({"type":"object","required":["memory_id","reason","actor"],"properties":{"memory_id":{"type":"string","pattern":"^MEM-[0-9]{3,}$"},"reason":{"type":"string"},"actor":{"type":"string"}},"additionalProperties":false}),
        handler: |root,args| { refuse_nested_dispatch(std::env::var(SUBAGENT_SESSION_ENV).ok().as_deref())?; archive_memory(root,req_str(args,"memory_id")?,req_str(args,"reason")?,req_str(args,"actor")?).map(|m|text(json!(m))).map_err(|e|e.to_string()) },
    },
    ToolSpec {
        name: "lite_roadmap",
        category: "Lite",
        description: "Read every milestone with its full task list and any parse diagnostics. Read-only.",
        schema_fn: empty_schema,
        handler: |root, _args| Ok(text(json!(read_roadmap(root)))),
    },
    ToolSpec {
        name: "lite_log_read",
        category: "Lite",
        description: "Read the newest log lines (default 20). Read-only.",
        schema_fn: || json!({
            "type":"object",
            "properties":{"limit":{"type":"integer","minimum":1,"maximum":500,"default":20}},
            "additionalProperties":false
        }),
        handler: |root, args| {
            let limit = opt_u64(args, "limit").map(|value| value as usize);
            Ok(text(json!(log_read(root, limit))))
        },
    },
    // Milestones
    ToolSpec {
        name: "lite_milestone_create",
        category: "Lite",
        description: "Create a milestone in status `proposed` with its task list, then regenerate ROADMAP.md and log the action. The operator must approve it in the app before work starts.",
        schema_fn: || json!({
            "type":"object",
            "required":["title","outcome","tasks"],
            "properties":{
                "title":{"type":"string"},
                "outcome":{"type":"string","description":"The user or business outcome this milestone delivers."},
                "tasks":{"type":"array","items":{"type":"string"},"minItems":1,"description":"Short task titles; ids T-01, T-02, ... are assigned in order."},
                "priority":{"type":"integer","minimum":1,"description":"1 = first. Defaults to last."},
                "by": by_property()
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            let input = MilestoneCreate {
                title: req_str(args, "title")?.to_string(),
                outcome: opt_str(args, "outcome").unwrap_or_default().to_string(),
                priority: opt_u64(args, "priority").map(|value| value as u32),
                tasks: req_str_vec(args, "tasks")?,
                by: by(args).to_string(),
            };
            milestone_create(root, input)
                .map(|milestone| text(json!(milestone)))
                .map_err(|error| error.to_string())
        },
    },
    ToolSpec {
        name: "lite_milestone_status",
        category: "Lite",
        description: "Move a milestone between statuses (proposed, approved, active, done, dropped). Agents may do approved->active, active->done, and drop or reopen. Only `by: operator` may set `approved`.",
        schema_fn: || json!({
            "type":"object",
            "required":["milestone_id","status"],
            "properties":{
                "milestone_id":{"type":"string","description":"M-NN"},
                "status":{"enum": MILESTONE_STATUSES},
                "reason":{"type":"string"},
                "by": by_property()
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            milestone_set_status(
                root,
                req_str(args, "milestone_id")?,
                req_str(args, "status")?,
                by(args),
                opt_str(args, "reason"),
            )
            .map(|milestone| text(json!(milestone)))
            .map_err(|error| error.to_string())
        },
    },
    ToolSpec {
        name: "lite_milestones_reorder",
        category: "Lite",
        description: "Set milestone priorities: the listed ids come first in the given order, the rest keep their relative order after them.",
        schema_fn: || json!({
            "type":"object",
            "required":["milestone_ids"],
            "properties":{
                "milestone_ids":{"type":"array","items":{"type":"string"},"minItems":1},
                "by": by_property()
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            milestones_reorder(root, &req_str_vec(args, "milestone_ids")?, by(args))
                .map(|order| text(json!(order)))
                .map_err(|error| error.to_string())
        },
    },
    // Tasks
    ToolSpec {
        name: "lite_task_add",
        category: "Lite",
        description: "Append one task to a milestone. Returns the new task with its id.",
        schema_fn: || json!({
            "type":"object",
            "required":["milestone_id","title"],
            "properties":{
                "milestone_id":{"type":"string","description":"M-NN"},
                "title":{"type":"string"},
                "by": by_property()
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            task_add(
                root,
                req_str(args, "milestone_id")?,
                req_str(args, "title")?,
                by(args),
            )
            .map(|task| text(json!(task)))
            .map_err(|error| error.to_string())
        },
    },
    ToolSpec {
        name: "lite_task_set",
        category: "Lite",
        description: "Set a task to `open`, `done`, or `blocked` (blocked needs a reason). Writes the milestone file and one log line together.",
        schema_fn: || json!({
            "type":"object",
            "required":["milestone_id","task_id","state"],
            "properties":{
                "milestone_id":{"type":"string","description":"M-NN"},
                "task_id":{"type":"string","description":"T-NN"},
                "state":{"enum":["open","done","blocked"]},
                "reason":{"type":"string","description":"Required when state is blocked; optional otherwise."},
                "by": by_property()
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            let state = TaskState::parse(req_str(args, "state")?)
                .ok_or("state must be open, done, or blocked")?;
            task_set(
                root,
                req_str(args, "milestone_id")?,
                req_str(args, "task_id")?,
                state,
                opt_str(args, "reason"),
                by(args),
            )
            .map(|task| text(json!(task)))
            .map_err(|error| error.to_string())
        },
    },
    // Log and note
    ToolSpec {
        name: "lite_log",
        category: "Lite",
        description: "Append one free line to LOG.md: what was done, a decision, a finding. Keep it to one sentence.",
        schema_fn: || json!({
            "type":"object",
            "required":["message"],
            "properties":{
                "message":{"type":"string"},
                "target":{"type":"string","description":"Optional M-NN or M-NN/T-NN the line is about."},
                "kind":{"type":"string","description":"note (default), decision, finding, commit, test, ...","default":"note"},
                "by": by_property()
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            log_append(
                root,
                by(args),
                opt_str(args, "target"),
                opt_str(args, "kind").unwrap_or("note"),
                req_str(args, "message")?,
            )
            .map(|entry| text(json!(entry)))
            .map_err(|error| error.to_string())
        },
    },
    ToolSpec {
        name: "lite_note_set",
        category: "Lite",
        description: "Replace the short agent note shown on the Pulse page (max 2000 characters). Supports Markdown, rendered on Pulse. Use it for one thing the operator should know right now. Clearing requires an explicit empty text string; omission or non-string text is an error.",
        schema_fn: || json!({
            "type":"object",
            "required":["text"],
            "properties":{
                "text":{"type":"string","description":"Required. Supply an explicit empty string to clear the note."},
                "by": by_property()
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            let text_value = args.get("text").and_then(Value::as_str).ok_or("text missing or not a string")?;
            note_set(root, text_value, by(args))
                .map(|outcome| text(json!(outcome)))
                .map_err(|error| error.to_string())
        },
    },
    // Sub-agents (#17)
    ToolSpec {
        name: "lite_subagent_request",
        category: "Lite",
        description: "Ask the operator to dispatch a sub-agent for one bounded job. Writes a pending request under .lmbrain-lite/subagents/; the app shows it in Sessions with Dispatch and Decline, nothing starts on its own. State `tier` as the kind of work (implementation, mechanical, research): the app picks the model and never the expensive one. For rework, pass `rework_of` with the earlier request id and put only the review feedback in `brief`: the rework goes back to the sub-agent that did the work, and task, files, tier, done_when and the name are inherited. Sub-agents cannot call this.",
        schema_fn: || json!({
            "type":"object",
            "required":["brief"],
            "properties":{
                "task":{"type":"string","description":"M-NN or M-NN/T-NN the job serves. Must exist. Required unless rework_of is given."},
                "title":{"type":"string","description":"Short title; the session label is derived from it. Required unless rework_of is given."},
                "brief":{"type":"string","description":"Self-contained: what to build, the contract to respect, what is already decided. The sub-agent sees nothing else. For a rework: only what changed, the review feedback."},
                "files":{"type":"array","items":{"type":"string"},"description":"Workspace-relative paths the sub-agent may touch. Empty means: the scope the brief describes (or, for a rework, the original's files)."},
                "done_when":{"type":"string","description":"How the sub-agent can tell it is done (tests, a command, an observable result). Required unless rework_of is given."},
                "tier":{"enum": SubagentTier::ALL, "description":"Required unless rework_of is given."},
                "rework_of":{"type":"string","description":"SA-NN of the earlier request this reworks. Read the outcome's `route` and `context_reused` back with lite_subagent_list: when context was not reused, restate what matters."},
                "by": by_property()
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            refuse_nested_dispatch(std::env::var(SUBAGENT_SESSION_ENV).ok().as_deref())?;
            let rework_of = opt_str(args, "rework_of").map(str::to_string);
            let tier = match opt_str(args, "tier") {
                Some(value) => SubagentTier::parse(value)
                    .ok_or("tier must be implementation, mechanical, or research")?,
                None => match &rework_of {
                    Some(original) => subagent_read(root, original).map_err(|error| error.to_string())?.tier,
                    None => return Err("tier missing".into()),
                },
            };
            let required_unless_rework = |key: &str| -> Result<String, String> {
                match opt_str(args, key) {
                    Some(value) => Ok(value.to_string()),
                    None if rework_of.is_some() => Ok(String::new()),
                    None => Err(format!("{key} missing")),
                }
            };
            let input = SubagentRequestInput {
                task: required_unless_rework("task")?,
                title: required_unless_rework("title")?,
                brief: req_str(args, "brief")?.to_string(),
                files: match args.get("files") {
                    Some(_) => req_str_vec(args, "files")?,
                    None if rework_of.is_some() => Vec::new(),
                    None => return Err("files missing".into()),
                },
                done_when: required_unless_rework("done_when")?,
                tier,
                by: by(args).to_string(),
                rework_of,
            };
            subagent_request(root, input)
                .map(|request| text(json!(request)))
                .map_err(|error| error.to_string())
        },
    },
    ToolSpec {
        name: "lite_subagent_list",
        category: "Lite",
        description: "Read every sub-agent request with its state (pending, dispatched, declined, closed), the session and model that served it, the reason when declined, whether it is awaiting review, and for a rework the route taken and `context_reused`. Read-only; use it to wait, retry, or replan.",
        schema_fn: || json!({
            "type":"object",
            "properties":{"state":{"enum":["pending","dispatched","declined","closed"],"description":"Optional filter."}},
            "additionalProperties":false
        }),
        handler: |root, args| {
            let filter = opt_str(args, "state").and_then(SubagentState::parse);
            let requests: Vec<_> = subagent_list(root)
                .into_iter()
                .filter(|request| filter.map_or(true, |state| request.state == state))
                .collect();
            Ok(text(json!(requests)))
        },
    },
    // Dream journal
    ToolSpec {
        name: "dream_capture",
        category: "Dream",
        description: "Only after an explicit operator invitation to a bounded dreaming session: capture one grounded, tentative technical- or design-debt observation. It never creates a milestone or task.",
        schema_fn: || json!({
            "type":"object",
            "required":["title","classification","confidence","related_artifacts","context_digest","rationale","suggested_disposition","actor"],
            "properties":{
                "title":{"type":"string"},
                "classification":{"enum":["technical-debt","design-debt"]},
                "confidence":{"enum":["low","medium","high"]},
                "area":{"type":["string","null"]},
                "related_artifacts":{"type":"array","items":{"type":"string"},"minItems":1,"description":"Milestone/task ids or file paths the observation is grounded in."},
                "context_digest":{"type":"string","description":"Digest/timestamp of the bounded project context examined."},
                "rationale":{"type":"string"},
                "suggested_disposition":{"type":"string"},
                "actor":{"type":"string"}
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            let input: DreamCreateInput =
                serde_json::from_value(args.clone()).map_err(|error| error.to_string())?;
            capture_dream(root, input)
                .map(|result| text(json!(result)))
                .map_err(|error| error.to_string())
        },
    },
    // Kit feedback
    ToolSpec {
        name: "lmbrain_feedback_record",
        category: "Feedback",
        description: "Append one evidence-backed observation about LMBrain Lite itself (kit, app, or MCP) to the portable kit feedback report. Never changes project state.",
        schema_fn: || json!({
            "type":"object",
            "required":["category","severity","summary","observed_behavior","expected_behavior","impact","evidence","actor"],
            "properties":{
                "category":{"enum":["bug","usability","workflow","documentation","compatibility","performance","improvement"]},
                "severity":{"enum":["blocking","high","medium","low","info"]},
                "summary":{"type":"string"},
                "observed_behavior":{"type":"string"},
                "expected_behavior":{"type":"string"},
                "impact":{"type":"string"},
                "evidence":{"type":"string"},
                "workaround":{"type":["string","null"]},
                "suggested_improvement":{"type":["string","null"]},
                "related_note":{"type":["string","null"]},
                "actor":{"type":"string","description":"Normally `lead`."}
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            let input: KitFeedbackInput =
                serde_json::from_value(args.clone()).map_err(|error| error.to_string())?;
            record_kit_feedback(root, input)
                .map(|result| text(json!(result)))
                .map_err(|error| error.to_string())
        },
    },
    ToolSpec {
        name: "lmbrain_feedback_report",
        category: "Feedback",
        description: "Read-only parsed kit feedback report with typed notes, resolution events, and counts.",
        schema_fn: empty_schema,
        handler: |root, _args| {
            read_kit_feedback(root)
                .map(|result| text(json!(result)))
                .map_err(|error| error.to_string())
        },
    },
    ToolSpec {
        name: "lmbrain_feedback_resolve",
        category: "Feedback",
        description: "Append one lifecycle event to an existing kit feedback note: kind=resolved retires it against a release; kind=reconfirmed records it still reproduces.",
        schema_fn: || json!({
            "type":"object",
            "required":["note_id","kind","version","actor"],
            "properties":{
                "note_id":{"type":"string","description":"Existing KIT-NOTE-* ID."},
                "kind":{"enum":["resolved","reconfirmed"]},
                "version":{"type":"string"},
                "reference":{"type":["string","null"]},
                "actor":{"type":"string"}
            },
            "additionalProperties":false
        }),
        handler: |root, args| {
            let input: KitFeedbackResolutionInput =
                serde_json::from_value(args.clone()).map_err(|error| error.to_string())?;
            record_kit_feedback_resolution(root, input)
                .map(|result| text(json!(result)))
                .map_err(|error| error.to_string())
        },
    },
    // Harness environment
    ToolSpec {
        name: "harness_config_get",
        category: "Environment",
        description: "Read and validate project harness intent (.lmbrain-lite/HARNESSES.json). A missing manifest is reported as unconfigured.",
        schema_fn: empty_schema,
        handler: |root, _args| match load_harness_manifest(root) {
            Ok(manifest) => Ok(text(json!({
                "configured": true,
                "digest": canonical_manifest_digest(&manifest).map_err(|error| error.to_string())?,
                "manifest": manifest
            }))),
            Err(HarnessManifestError::Missing(_)) => Ok(text(json!({"configured": false}))),
            Err(error) => Err(error.to_string()),
        },
    },
    ToolSpec {
        name: "harness_config_validate",
        category: "Environment",
        description: "Validate a complete candidate harness manifest without writing it.",
        schema_fn: || json!({
            "type": "object",
            "required": ["manifest"],
            "properties": {"manifest": {"type": "object"}},
            "additionalProperties": false
        }),
        handler: |_root, args| {
            let manifest = candidate_manifest(args)?;
            Ok(text(json!({
                "valid": true,
                "digest": canonical_manifest_digest(&manifest).map_err(|error| error.to_string())?,
                "manifest": manifest
            })))
        },
    },
    ToolSpec {
        name: "harness_config_set",
        category: "Environment",
        description: "Atomically replace the harness manifest after strict validation. Approval and materialization are separate digest-bound actions.",
        schema_fn: || json!({
            "type": "object",
            "required": ["manifest"],
            "properties": {"manifest": {"type": "object"}},
            "additionalProperties": false
        }),
        handler: |root, args| {
            let manifest = candidate_manifest(args)?;
            set_harness_manifest(root, &manifest)
                .map(|result| text(json!(result)))
                .map_err(|error| error.to_string())
        },
    },
    ToolSpec {
        name: "harness_approval_status",
        category: "Environment",
        description: "Read the machine-local approval state of the harness manifest. Read-only.",
        schema_fn: empty_schema,
        handler: |root, _args| {
            let store = default_harness_approval_store_path()?;
            harness_approval_status(root, &store).map(|status| text(json!(status)))
        },
    },
    ToolSpec {
        name: "harness_manifest_approve",
        category: "Environment",
        description: "Approve the exact previewed harness manifest digest for this workspace.",
        schema_fn: || json!({
            "type": "object",
            "required": ["expected_digest"],
            "properties": {"expected_digest": {"type":"string"}},
            "additionalProperties": false
        }),
        handler: |root, args| {
            let expected = req_str(args, "expected_digest")?;
            let store = default_harness_approval_store_path()?;
            approve_harness_manifest(root, &store, expected, "lead").map(|status| text(json!(status)))
        },
    },
    ToolSpec {
        name: "harness_approval_revoke",
        category: "Environment",
        description: "Revoke this workspace's harness manifest approval. Idempotent and audited.",
        schema_fn: empty_schema,
        handler: |root, _args| {
            let store = default_harness_approval_store_path()?;
            revoke_harness_approval(root, &store, "lead").map(|status| text(json!(status)))
        },
    },
    ToolSpec {
        name: "harness_plan_preview",
        category: "Environment",
        description: "Preview the native host files the approved manifest would write. Read-only.",
        schema_fn: empty_schema,
        handler: |root, _args| {
            let command = mcp_server_command()?;
            plan_harness_configuration(root, &command).map(|plan| text(json!(plan)))
        },
    },
    ToolSpec {
        name: "harness_config_apply",
        category: "Environment",
        description: "Materialize the approved harness manifest into native host files. Requires the approved digest.",
        schema_fn: || json!({
            "type": "object",
            "required": ["expected_digest"],
            "properties": {"expected_digest": {"type":"string"}},
            "additionalProperties": false
        }),
        handler: |root, args| {
            let expected = req_str(args, "expected_digest")?;
            let store = default_harness_approval_store_path()?;
            let command = mcp_server_command()?;
            apply_approved_harness_configuration(root, &store, &command, expected, "lead")
                .map(|result| text(json!(result)))
        },
    },
    ToolSpec {
        name: "harness_drift_status",
        category: "Environment",
        description: "Compare applied native-file hashes against disk and report drift. Read-only.",
        schema_fn: empty_schema,
        handler: |root, _args| {
            let store = default_harness_approval_store_path()?;
            let applied = lmbrain_core::harness_environment::applied_files(root, &store)?;
            let drift = lmbrain_core::harness_environment::detect_drift(root, &applied);
            Ok(text(json!({"applied_files": applied, "drift": drift})))
        },
    },
];

// ─── Writing contract (0.2.3) ─────────────────────────────────────

/// The free-text arguments of every writing tool. `name[]` is each string of
/// a list; `name[].key` is a key of each object in a list. Each one carries
/// the STE sentence in its schema and is checked after a successful write.
pub static WRITING_FIELDS: &[(&str, &[(&str, TextKind)])] = &[
    ("lite_milestone_create", &[("title", TextKind::Procedural), ("outcome", TextKind::Descriptive), ("tasks[]", TextKind::Procedural)]),
    ("lite_milestone_status", &[("reason", TextKind::Descriptive)]),
    ("lite_task_add", &[("title", TextKind::Procedural)]),
    ("lite_task_set", &[("reason", TextKind::Descriptive)]),
    ("lite_log", &[("message", TextKind::Descriptive)]),
    ("lite_note_set", &[("text", TextKind::Descriptive)]),
    ("lite_memory_remember", &[("summary", TextKind::Descriptive), ("relevance", TextKind::Descriptive), ("observation", TextKind::Descriptive), ("context", TextKind::Descriptive), ("evidence[].note", TextKind::Descriptive)]),
    ("lite_memory_archive", &[("reason", TextKind::Descriptive)]),
    ("lite_subagent_request", &[("title", TextKind::Procedural), ("brief", TextKind::Descriptive), ("done_when", TextKind::Procedural)]),
    ("dream_capture", &[("title", TextKind::Descriptive), ("rationale", TextKind::Descriptive), ("suggested_disposition", TextKind::Descriptive)]),
    ("lmbrain_feedback_record", &[("summary", TextKind::Descriptive), ("observed_behavior", TextKind::Descriptive), ("expected_behavior", TextKind::Descriptive), ("impact", TextKind::Descriptive), ("evidence", TextKind::Descriptive), ("workaround", TextKind::Descriptive), ("suggested_improvement", TextKind::Descriptive)]),
];

fn writing_fields(tool: &str) -> &'static [(&'static str, TextKind)] {
    WRITING_FIELDS
        .iter()
        .find(|(name, _)| *name == tool)
        .map_or(&[], |(_, fields)| fields)
}

/// Add the STE sentence to the description of each free-text parameter.
fn with_writing_rule(tool: &str, mut schema: Value) -> Value {
    for (field, _) in writing_fields(tool) {
        let top = field.split('[').next().unwrap_or(field);
        let Some(property) = schema
            .get_mut("properties")
            .and_then(|properties| properties.get_mut(top))
        else {
            continue;
        };
        let target = match field.split_once("[].") {
            Some((_, key)) => property
                .get_mut("items")
                .and_then(|items| items.get_mut("properties"))
                .and_then(|properties| properties.get_mut(key)),
            None => Some(property),
        };
        let Some(target) = target.and_then(Value::as_object_mut) else {
            continue;
        };
        let description = match target.get("description").and_then(Value::as_str) {
            Some(existing) => format!("{existing} {PARAMETER_RULE}"),
            None => PARAMETER_RULE.to_string(),
        };
        target.insert("description".into(), Value::String(description));
    }
    schema
}

/// Check the free-text arguments of a writing tool. The write is already
/// done: the warnings never stop it.
pub fn writing_warnings(tool: &str, args: &Value) -> Vec<WritingWarning> {
    let mut out = Vec::new();
    for (field, kind) in writing_fields(tool) {
        match field.split_once('[') {
            None => {
                if let Some(text) = args.get(*field).and_then(Value::as_str) {
                    out.extend(check_text(field, text, *kind));
                }
            }
            Some((top, rest)) => {
                let key = rest.strip_prefix("].");
                for (index, item) in args
                    .get(top)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .enumerate()
                {
                    let (text, name) = match key {
                        Some(key) => (item.get(key).and_then(Value::as_str), format!("{top}[{index}].{key}")),
                        None => (item.as_str(), format!("{top}[{index}]")),
                    };
                    if let Some(text) = text {
                        out.extend(check_text(&name, text, *kind));
                    }
                }
            }
        }
    }
    out.sort_by_key(|warning| warning.rule);
    out
}

pub fn tools() -> Vec<Value> {
    TOOLS
        .iter()
        .map(|spec| {
            json!({
                "name": spec.name,
                "description": spec.description,
                "inputSchema": with_writing_rule(spec.name, (spec.schema_fn)())
            })
        })
        .collect()
}

pub fn call(root: &Path, params: &Value) -> Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or("tool name missing")?;
    let args = params.get("arguments").unwrap_or(&Value::Null);

    for spec in TOOLS {
        if spec.name == name {
            let mut result = (spec.handler)(root, args)?;
            let warnings = writing_warnings(name, args);
            if !warnings.is_empty() {
                if let Some(content) = result.get_mut("content").and_then(Value::as_array_mut) {
                    content.push(json!({
                        "type": "text",
                        "text": json!({ "writing_warnings": warnings }).to_string()
                    }));
                }
            }
            return Ok(result);
        }
    }

    Err("unknown tool".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspace() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".lmbrain-lite/milestones")).unwrap();
        std::fs::write(dir.path().join(".lmbrain-lite/VERSION"), "0.1.0\n").unwrap();
        dir
    }

    fn call_tool(root: &Path, name: &str, arguments: Value) -> Result<Value, String> {
        call(root, &json!({"name": name, "arguments": arguments}))
    }

    fn payload(value: &Value) -> Value {
        serde_json::from_str(value["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn tool_names_are_unique_and_lite_first() {
        let names: Vec<&str> = TOOLS.iter().map(|spec| spec.name).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len());
        assert_eq!(names[0], "lite_digest");
        assert!(names.iter().all(|name| !name.starts_with("spec_")));
        assert!(names.iter().all(|name| !name.starts_with("debt_")));
        assert!(names.iter().all(|name| !name.starts_with("review_")));
    }

    #[test]
    fn every_schema_renders() {
        for tool in tools() {
            assert!(tool["inputSchema"]["type"] == "object", "{}", tool["name"]);
        }
    }

    #[test]
    fn lite_workflow_end_to_end() {
        let dir = workspace();
        let created = payload(
            &call_tool(
                dir.path(),
                "lite_milestone_create",
                json!({"title":"Login","outcome":"Users can log in","tasks":["Form","API"]}),
            )
            .unwrap(),
        );
        assert_eq!(created["id"], "M-01");
        assert_eq!(created["status"], "proposed");

        let refused = call_tool(
            dir.path(),
            "lite_milestone_status",
            json!({"milestone_id":"M-01","status":"approved"}),
        )
        .unwrap_err();
        assert!(refused.contains("operator"));

        call_tool(
            dir.path(),
            "lite_milestone_status",
            json!({"milestone_id":"M-01","status":"approved","by":"operator"}),
        )
        .unwrap();
        call_tool(
            dir.path(),
            "lite_milestone_status",
            json!({"milestone_id":"M-01","status":"active"}),
        )
        .unwrap();

        let task = payload(
            &call_tool(
                dir.path(),
                "lite_task_set",
                json!({"milestone_id":"M-01","task_id":"T-01","state":"done","by":"sub:ui"}),
            )
            .unwrap(),
        );
        assert_eq!(task["state"], "done");

        let added = payload(
            &call_tool(
                dir.path(),
                "lite_task_add",
                json!({"milestone_id":"M-01","title":"Tests"}),
            )
            .unwrap(),
        );
        assert_eq!(added["id"], "T-03");

        call_tool(
            dir.path(),
            "lite_log",
            json!({"message":"ran the suite","kind":"test","target":"M-01"}),
        )
        .unwrap();
        call_tool(
            dir.path(),
            "lite_note_set",
            json!({"text":"Deploy needs a key"}),
        )
        .unwrap();

        let digest = payload(&call_tool(dir.path(), "lite_digest", json!({})).unwrap());
        assert_eq!(digest["active_milestone"]["id"], "M-01");
        assert_eq!(digest["done_tasks"], 1);
        assert_eq!(digest["total_tasks"], 3);
        assert_eq!(digest["note"]["text"], "Deploy needs a key");
        assert_eq!(digest["recent_log"][0]["kind"], "test");
        assert!(digest["recent_log"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["by"] == "sub:ui"));

        let log = payload(&call_tool(dir.path(), "lite_log_read", json!({"limit": 1})).unwrap());
        assert_eq!(log.as_array().unwrap().len(), 1);
    }

    #[test]
    fn note_argument_errors_preserve_previous_bytes() {
        let dir = workspace();
        let path = dir.path().join(".lmbrain-lite/NOTE.md");
        call_tool(
            dir.path(),
            "lite_note_set",
            json!({"text":"Keep this hand-off"}),
        )
        .unwrap();
        let before = std::fs::read(&path).unwrap();
        for args in [
            json!({}),
            json!({"note":"wrong key"}),
            json!({"text":42}),
            json!({"text":{}}),
            json!({"text":null}),
            json!({"text":"x".repeat(2001)}),
            json!({"text":"   "}),
        ] {
            let error = call_tool(dir.path(), "lite_note_set", args).unwrap_err();
            assert!(error.contains("text") || error.contains("2000"), "{error}");
            assert_eq!(std::fs::read(&path).unwrap(), before);
        }
    }

    #[test]
    fn notes_round_trip_and_explicit_clear_has_an_outcome() {
        let dir = workspace();
        for note in [
            "x".repeat(38),
            "x".repeat(600),
            "x".repeat(900),
            "Next: review\nThen ship.\n\nKeep context.".into(),
        ] {
            let result = payload(
                &call_tool(
                    dir.path(),
                    "lite_note_set",
                    json!({"text":note,"by":"lead: notes"}),
                )
                .unwrap(),
            );
            assert_eq!(result["cleared"], false);
            assert_eq!(result["note"]["text"], note);
            assert_eq!(result["note"]["by"], "lead: notes");
            let digest = payload(&call_tool(dir.path(), "lite_digest", json!({})).unwrap());
            assert_eq!(digest["note"]["text"], note);
            let bytes = std::fs::read_to_string(dir.path().join(".lmbrain-lite/NOTE.md")).unwrap();
            assert!(bytes.ends_with(&format!("\n{note}\n")));
        }
        let clear = payload(&call_tool(dir.path(), "lite_note_set", json!({"text":""})).unwrap());
        assert_eq!(clear, json!({"note":null,"cleared":true}));
        let digest = payload(&call_tool(dir.path(), "lite_digest", json!({})).unwrap());
        assert!(digest["note"].is_null());
    }

    #[test]
    fn subagent_requests_are_written_listed_and_never_nested() {
        let dir = workspace();
        call_tool(
            dir.path(),
            "lite_milestone_create",
            json!({"title":"Login","outcome":"Users can log in","tasks":["Form","API"]}),
        )
        .unwrap();
        let request = payload(
            &call_tool(
                dir.path(),
                "lite_subagent_request",
                json!({"task":"M-01/T-02","title":"API client","brief":"Write the client.","files":["src/api.ts"],"done_when":"vitest passes","tier":"mechanical"}),
            )
            .unwrap(),
        );
        assert_eq!(request["id"], "SA-01");
        assert_eq!(request["state"], "pending");
        assert_eq!(request["tier"], "mechanical");
        assert!(
            request["model"].is_null(),
            "no model is chosen by the agent"
        );

        let bad_tier = call_tool(
            dir.path(),
            "lite_subagent_request",
            json!({"task":"M-01","title":"x","brief":"y","files":[],"done_when":"z","tier":"opus"}),
        )
        .unwrap_err();
        assert!(bad_tier.contains("tier"));
        let from_sub = call_tool(
            dir.path(),
            "lite_subagent_request",
            json!({"task":"M-01","title":"x","brief":"y","files":[],"done_when":"z","tier":"research","by":"sub:api"}),
        )
        .unwrap_err();
        assert!(from_sub.contains("sub-agent"));

        let listed = payload(&call_tool(dir.path(), "lite_subagent_list", json!({})).unwrap());
        assert_eq!(listed.as_array().unwrap().len(), 1);
        // A rework of work that was never dispatched is refused; one of
        // dispatched work inherits the original's shape (#22).
        let premature = call_tool(
            dir.path(),
            "lite_subagent_request",
            json!({"rework_of":"SA-01","brief":"Handle 401s."}),
        )
        .unwrap_err();
        assert!(premature.contains("never dispatched"), "{premature}");
        lmbrain_core::subagent_mark_dispatched(
            dir.path(),
            "SA-01",
            &lmbrain_core::SubagentDispatch {
                session_id: "s".into(),
                host: "claude".into(),
                model: "haiku".into(),
                host_session_id: Some("s".into()),
                route: None,
                worktree: None,
            },
        )
        .unwrap();
        let rework = payload(
            &call_tool(
                dir.path(),
                "lite_subagent_request",
                json!({"rework_of":"SA-01","brief":"Handle 401s."}),
            )
            .unwrap(),
        );
        assert_eq!(rework["id"], "SA-02");
        assert_eq!(rework["rework_of"], "SA-01");
        assert_eq!(rework["task"], "M-01/T-02");
        assert_eq!(rework["tier"], "mechanical");
        assert_eq!(rework["name"], "api-client");
        assert_eq!(rework["files"], json!(["src/api.ts"]));
        let none = payload(
            &call_tool(
                dir.path(),
                "lite_subagent_list",
                json!({"state":"declined"}),
            )
            .unwrap(),
        );
        assert!(none.as_array().unwrap().is_empty());

        assert!(refuse_nested_dispatch(None).is_ok());
        assert!(refuse_nested_dispatch(Some("  ")).is_ok());
        let nested = refuse_nested_dispatch(Some("SA-01")).unwrap_err();
        assert!(nested.contains("SA-01") && nested.contains("one level"));
    }

    #[test]
    fn writing_tools_warn_but_still_write() {
        let dir = workspace();
        let result = call_tool(
            dir.path(),
            "lite_log",
            json!({"message":"Ho aggiunto il controllo della lingua e sono stati corretti i test."}),
        )
        .unwrap();
        let warnings: Value = serde_json::from_str(
            result["content"][1]["text"].as_str().expect("a warnings item"),
        )
        .unwrap();
        assert_eq!(warnings["writing_warnings"][0]["rule"], "not-english");
        assert_eq!(warnings["writing_warnings"][0]["field"], "message");
        let log = payload(&call_tool(dir.path(), "lite_log_read", json!({"limit": 1})).unwrap());
        assert!(log[0]["message"].as_str().unwrap().starts_with("Ho aggiunto"));

        let clean = call_tool(dir.path(), "lite_log", json!({"message":"Ran the tests. They pass."})).unwrap();
        assert_eq!(clean["content"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn list_items_are_checked_with_their_index() {
        let warnings = writing_warnings(
            "lite_milestone_create",
            &json!({"title":"Code index","outcome":"The agent uses the index.","tasks":["Add the entry","Aggiungere il controllo della lingua per il sidecar"]}),
        );
        assert_eq!(warnings[0].field, "tasks[1]");
        let warnings = writing_warnings(
            "lite_memory_remember",
            &json!({"observation":"It is fine.","evidence":[{"path":"a","note":"Questo file contiene il codice della pagina"}]}),
        );
        assert_eq!(warnings[0].field, "evidence[0].note");
    }

    #[test]
    fn every_free_text_parameter_carries_the_writing_rule() {
        let listed = tools();
        for (tool, fields) in WRITING_FIELDS {
            let spec = listed
                .iter()
                .find(|spec| spec["name"] == *tool)
                .unwrap_or_else(|| panic!("{tool} is not a tool"));
            for (field, _) in *fields {
                let top = field.split('[').next().unwrap();
                let property = &spec["inputSchema"]["properties"][top];
                let target = match field.split_once("[].") {
                    Some((_, key)) => &property["items"]["properties"][key],
                    None => property,
                };
                let description = target["description"].as_str().unwrap_or_default();
                assert!(
                    description.contains(PARAMETER_RULE),
                    "{tool}.{field} has no writing rule"
                );
            }
        }
        for name in ["lite_log", "lite_note_set", "lite_task_add", "lite_subagent_request"] {
            assert!(WRITING_FIELDS.iter().any(|(tool, _)| *tool == name));
        }
    }

    #[test]
    fn the_digest_carries_the_writing_rules() {
        let dir = workspace();
        let digest = payload(&call_tool(dir.path(), "lite_digest", json!({})).unwrap());
        assert!(digest["writing_rules"].as_str().unwrap().contains("ASD-STE100"));
    }

    #[test]
    fn unknown_tool_is_refused() {
        let dir = workspace();
        assert_eq!(
            call_tool(dir.path(), "spec_start", json!({})).unwrap_err(),
            "unknown tool"
        );
    }
}
