import { describe, expect, it } from "vitest";
import { STARTERS, starterText } from "../lib/starters";

describe("session starters against an older kit", () => {
  it("copies the pointer when the workspace has the template", async () => {
    const starter = STARTERS.find((entry) => entry.template === "resume-milestone-prompt.md")!;
    const text = await starterText(starter, "E:/project", async () => true);
    expect(text).toBe("Read .lmbrain-lite/templates/resume-milestone-prompt.md and follow it.");
  });

  it("copies the full prompt when the template is missing", async () => {
    const starter = STARTERS.find((entry) => entry.template === "resume-milestone-prompt.md")!;
    const text = await starterText(starter, "E:/project", async () => false);
    expect(text).toBe(starter.text);
    expect(text).not.toContain("Read .lmbrain-lite/templates/");
  });

  it("still yields something usable with no workspace open", async () => {
    for (const starter of STARTERS) {
      const text = await starterText(starter, undefined, async () => {
        throw new Error("must not be consulted without a workspace");
      });
      expect(text).toBe(starter.text);
      expect(text.length).toBeGreaterThan(0);
    }
  });

  it("gives every starter a fallback that stands on its own", () => {
    for (const starter of STARTERS) {
      expect(starter.template.endsWith(".md")).toBe(true);
      expect(starter.text.trim().length).toBeGreaterThan(20);
    }
  });
});
