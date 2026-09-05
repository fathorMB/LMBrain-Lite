/**
 * Each starter points at a kit template and also carries that template's text.
 * A workspace can be on an older kit than the app — kit upgrades are the
 * operator's decision — so the pointer is only copied when the file is
 * actually there. A starter should not be the thing that discovers a stale kit.
 */
export const STARTERS: Array<{ title: string; hint: string; template: string; text: string }> = [
  {
    title: "Lead bootstrap prompt",
    hint: "First session in a fresh kit",
    template: "lead-bootstrap-prompt.md",
    text: "Read .lmbrain-lite/templates/lead-bootstrap-prompt.md and follow it.",
  },
  {
    title: "Resume the active milestone",
    hint: "Any later session",
    template: "resume-milestone-prompt.md",
    text: "Call lite_digest, then continue the active milestone task by task. Log as you go.",
  },
  {
    title: "Invite a dreaming session",
    hint: "Bounded observation pass · writes only to the dream journal",
    template: "dreaming-session-prompt.md",
    text: "You are invited to a bounded dreaming session. Call lite_digest, then look only at the context it returns and the artifacts it names. Capture with dream_capture the technical- and design-debt observations you can ground in a specific file, milestone or task — each one needs its related_artifacts and a rationale that says what you actually saw. Do not create or change milestones or tasks, do not touch code, and do not promote a dream into work. Stop when that context is exhausted and tell me what you captured.",
  },
  {
    title: "Carve out an isolated feature",
    hint: "Request a sub-agent for a slice · dispatch it here · review after",
    template: "carve-out-prompt.md",
    text: "Call lite_digest first. From the work in progress, carve out one small feature that another agent could build in isolation, with no access to this session: narrow surface, few dependencies on what is currently in flight, and a result that drops back into the branch. Then request a sub-agent for it with lite_subagent_request: the task it serves, a self-contained brief (what to build, what is already decided, what not to touch), the files it may touch, how it can tell it is done, and the tier that names the kind of work. Do not build it yourself and do not change the roadmap. I will dispatch or decline the request in Sessions; read the outcome back with lite_subagent_list. When the work comes back, you own the review against your brief and its exit criterion.",
  },
];

/** The pointer when the workspace has the template, the full prompt when it does not. */
export async function starterText(
  starter: { template: string; text: string },
  workspacePath: string | undefined,
  exists: (path: string) => Promise<boolean>,
): Promise<string> {
  if (!workspacePath) return starter.text;
  const path = `${workspacePath}/.lmbrain-lite/templates/${starter.template}`;
  return (await exists(path))
    ? `Read .lmbrain-lite/templates/${starter.template} and follow it.`
    : starter.text;
}
