import type { StandardProjectInventory } from "../types";

/**
 * The prompt the operator hands to the agent after the mechanical take-over
 * of an LMBrain standard project (#23). Written for Lite, the way the kit
 * migration prompt is: it names only artifacts the Lite kit really has and
 * drives every write through the `lite_*` tools, so each milestone and task
 * is created validated and lands in the log. It never lets the agent invent
 * a milestone or a task that has no source in the standard project, and it
 * requires a report of what was left behind.
 */

function normalizePath(path?: string | null): string {
  const trimmed = path?.trim();
  if (!trimmed) return "";
  return trimmed.replace(/^\\\\\?\\/, "").replace(/^\/\/\?\//, "").replace(/\\/g, "/");
}

function plural(count: number, one: string, many = `${one}s`): string {
  return `${count} ${count === 1 ? one : many}`;
}

export interface TakeoverPromptInput {
  projectPath: string;
  inventory: StandardProjectInventory;
}

export function buildTakeoverPrompt({ projectPath, inventory }: TakeoverPromptInput): string {
  const milestones = inventory.milestones.length
    ? inventory.milestones.map((m) => `  - ${m.id} — ${m.title || "(untitled)"} · status ${m.status || "unknown"} · ${plural(m.specs, "spec")}`).join("\n")
    : "  - (the standard ROADMAP.md lists no milestones)";
  const specs = inventory.specs_by_state
    .filter((state) => state.count > 0)
    .map((state) => `${state.family} ${state.count}`)
    .join(", ");
  const leftBehind = inventory.left_behind.length
    ? inventory.left_behind.map((family) => `  - ${family.family} (${family.count}): ${family.note}`).join("\n")
    : "  - nothing: the standard project held only families Lite carries";

  return `You are the lead agent. This repository was an LMBrain standard project and has just been taken over as an LMBrain Lite project. The app did the mechanical part: \`.lmbrain-lite/\` exists from the bundled kit, \`knowledge/\`, \`skills/\`, \`design/\` and \`reports/\` were carried across, the sidecar is registered, and \`AGENTS.md\` points at the Lite contract. The semantic part is yours, and it goes through the \`lite_*\` tools only.

Project path: ${normalizePath(projectPath)}
Standard archive: .lmbrain/ (read-only, never to be updated)

What the archive holds:
- Milestones in .lmbrain/ROADMAP.md:
${milestones}
- Specs by state: ${specs || "none"} (${plural(inventory.specs_total, "spec")} to convert; discarded specs are not converted)
- Families with no destination in Lite:
${leftBehind}

Work in this order:

1. Call \`lite_digest\`. Expect an empty roadmap: the app created no milestone and no task, on purpose.
2. Read \`.lmbrain-lite/AGENT.md\`: it is your contract now. \`.lmbrain/\` is legacy material, readable for reference, never to be updated. Project state lives in \`.lmbrain-lite/\` and is changed only through \`lite_*\` tools.
3. Read \`.lmbrain/ROADMAP.md\`. Create one Lite milestone per standard milestone with \`lite_milestone_create\`, in the same order, keeping the outcome text. Mirror the standard status where Lite has it (\`done\` stays done; \`active\` and the rest become \`proposed\` for the operator to approve, then move them with \`lite_milestone_status\` once approved). Do not invent a milestone that has no \`### M-NN\` section in the standard roadmap.
4. For each non-discarded spec, read the spec file itself, not just its title, and turn it into tasks on the milestone that referenced it with \`lite_task_add\`: one task per concrete deliverable the spec describes, in the spec's own words, with the spec id in the task title. Specs already \`done\` become tasks set \`done\` with \`lite_task_set\`. Do not invent a task that has no source in a spec.
5. Read \`.lmbrain/STATUS.md\` and compress it into the single Pulse note with \`lite_note_set\`: only what the operator must know right now, at most 2000 characters. History belongs to the archive, not to the note.
6. For every family listed above with no destination in Lite, decide per family: distil what is still true into a page under \`.lmbrain-lite/knowledge/\` (short, current, with [[wikilinks]]), or state explicitly that it was left behind. Do not copy reviews, debts, decisions, profiles, handoffs or MCP specs into Lite as they are; Lite has no such artifacts.
7. Log the conversion with \`lite_log\` as you go, so the operator sees it in Pulse.
8. Finish with one report: every milestone and task you created and its source, what you distilled into knowledge/, and what you left behind and why.

If a spec is ambiguous, or a milestone references specs that do not exist, say so in the report instead of guessing. Never write under \`.lmbrain/\`.

When a \`lite_*\` tool or a kit document does not do what the take-over needs, record it with \`lmbrain_feedback_record\`, with the evidence, and name the note in the report.`;
}
