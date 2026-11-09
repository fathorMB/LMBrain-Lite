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
    text: "Call lite_digest, then continue the active milestone task by task. Log as you go. When LMBrain Lite itself does not work as its documents say, record it at once with lmbrain_feedback_record, and name the note in your report.",
  },
  {
    title: "Invite a dreaming session",
    hint: "Bounded observation pass · writes only to the dream journal",
    template: "dreaming-session-prompt.md",
    text: "You are invited to a bounded dreaming session. Call lite_digest, then look only at the context it returns and the artifacts it names. Capture with dream_capture the technical- and design-debt observations you can ground in a specific file, milestone or task — each one needs its related_artifacts and a rationale that says what you actually saw. Do not create or change milestones or tasks, do not touch code, and do not promote a dream into work. Stop when that context is exhausted and tell me what you captured. A problem of LMBrain Lite itself is not a dream: record it with lmbrain_feedback_record.",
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
