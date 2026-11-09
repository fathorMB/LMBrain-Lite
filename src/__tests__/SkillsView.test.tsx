import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SkillsView } from "../components/Skills/SkillsView";
import { kindIcon, logMentions, matchesFilter, procedureLead, riskOf } from "../components/Skills/model";
import { getProjectLog } from "../lib/commands";
import { renderWithWorkspace } from "../test/testUtils";
import type { LogEntry, Skill } from "../types";

vi.mock("../lib/commands", () => ({ getProjectLog: vi.fn() }));

function skill(id: string, extra: Partial<Skill> = {}): Skill {
  return {
    id,
    title: `Title ${id}`,
    status: "active",
    kind: "verification",
    risk: "low",
    applies_to: [],
    commands: [],
    tags: [],
    body: "# Title\n\n## Purpose\n\nWhy.\n\n## Procedure\n\n1. Run `pnpm test`.\n2. Read the summary.\n",
    path: `.lmbrain-lite/skills/${id.toLowerCase()}.md`,
    updated: "2026-11-02",
    malformed: false,
    ...extra,
  };
}

const SKILLS = [
  skill("SKILL-001", { title: "Run the tests", commands: ["pnpm test", "pnpm lint"], applies_to: ["all"], tags: ["ci"], path: ".lmbrain-lite/skills/run-tests.md" }),
  skill("SKILL-002", { title: "Release", kind: "release", risk: "high", commands: ["pnpm version minor"] }),
  skill("SKILL-003", { title: "Check a migration", kind: "migration", risk: "medium", status: "draft" }),
  skill("SKILL-004", { title: "Broken", kind: null, risk: null, malformed: true, body: "" }),
];

const LOG: LogEntry[] = [
  { timestamp: "2026-11-09T10:00", by: "lead", target: "M-03/T-01", kind: "verify", message: "Ran SKILL-001: all green." },
  { timestamp: "2026-11-08T10:00", by: "lead", target: null, kind: "note", message: "Followed run-tests before the close." },
  { timestamp: "2026-11-07T10:00", by: "lead", target: null, kind: "note", message: "SKILL-0010 is a different skill." },
];

const writeText = vi.fn().mockResolvedValue(undefined);

describe("Skills (#50)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getProjectLog).mockResolvedValue(LOG);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  });

  it("explains what a skill is when there is none", () => {
    renderWithWorkspace(<SkillsView />, { state: { skills: [] } });
    expect(screen.getByText("No skills yet")).toBeDefined();
    expect(screen.getByText(/The app never runs it/)).toBeDefined();
    expect(screen.getByText(".lmbrain-lite/templates/skill.md")).toBeDefined();
  });

  it("shows the skills as cards with the risk, the kind, the state and the first step", async () => {
    renderWithWorkspace(<SkillsView />, { state: { skills: SKILLS } });
    const grid = screen.getByLabelText("4 skills");
    const first = within(grid).getByRole("button", { name: /^SKILL-001 Run the tests: low risk, verification, active/ });
    expect(first.className).toContain("lt-skill--low");
    expect(within(first).getByText("Run pnpm test.")).toBeDefined();
    await waitFor(() => expect(within(first).getByText("used 2× in the log")).toBeDefined());
    expect(within(grid).getByRole("button", { name: /^SKILL-003 Check a migration: medium risk, migration, draft/ }).className).toContain("is-inactive");
    expect(within(grid).getByRole("button", { name: /^SKILL-004 Broken: no risk set, general, active, needs repair/ })).toBeDefined();
  });

  it("filters by risk, verification, status and text", () => {
    renderWithWorkspace(<SkillsView />, { state: { skills: SKILLS } });
    fireEvent.click(within(screen.getByRole("group", { name: "Risk" })).getByRole("button", { name: /high/ }));
    expect(screen.getByLabelText("1 skills")).toBeDefined();
    fireEvent.click(within(screen.getByRole("group", { name: "Risk" })).getByRole("button", { name: /high/ }));
    fireEvent.click(within(screen.getByRole("group", { name: "Status" })).getByRole("button", { name: /not active/ }));
    expect(within(screen.getByLabelText("1 skills")).getByRole("button", { name: /SKILL-003/ })).toBeDefined();
    fireEvent.click(within(screen.getByRole("group", { name: "Status" })).getByRole("button", { name: /^All/ }));
    fireEvent.click(within(screen.getByRole("group", { name: "Verification" })).getByRole("button", { name: /release/ }));
    expect(screen.getByLabelText("1 skills")).toBeDefined();
    fireEvent.click(within(screen.getByRole("group", { name: "Verification" })).getByRole("button", { name: /release/ }));
    fireEvent.change(screen.getByLabelText("Search the skills"), { target: { value: "lint" } });
    expect(within(screen.getByLabelText("1 skills")).getByRole("button", { name: /SKILL-001/ })).toBeDefined();
    fireEvent.change(screen.getByLabelText("Search the skills"), { target: { value: "nothing" } });
    expect(screen.getByText("No skills match")).toBeDefined();
  });

  it("opens the procedure in a drawer with copy buttons, the facts and the log lines", async () => {
    const openDetailArtifact = vi.fn();
    renderWithWorkspace(<SkillsView />, { state: { skills: SKILLS }, context: { openDetailArtifact } });
    fireEvent.click(screen.getByRole("button", { name: /^SKILL-001/ }));
    const drawer = screen.getByRole("complementary", { name: "Skill details" });
    expect(within(drawer).getByRole("heading", { name: "Purpose" })).toBeDefined();
    fireEvent.click(within(drawer).getByRole("button", { name: "Copy: pnpm lint" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("pnpm lint"));
    fireEvent.click(within(drawer).getByRole("button", { name: "Copy all commands" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith("pnpm test\npnpm lint"));

    fireEvent.click(within(drawer).getByRole("tab", { name: "Facts" }));
    expect(within(drawer).getByText("ci")).toBeDefined();
    fireEvent.click(within(drawer).getByRole("button", { name: "Open the file" }));
    expect(openDetailArtifact).toHaveBeenCalledWith({ title: "Run the tests", path: ".lmbrain-lite/skills/run-tests.md" });

    await waitFor(() => expect(within(drawer).getByRole("tab", { name: "In the log · 2" })).toBeDefined());
    fireEvent.click(within(drawer).getByRole("tab", { name: "In the log · 2" }));
    expect(within(drawer).getByText("Ran SKILL-001: all green.")).toBeDefined();
  });
});

describe("Skills model", () => {
  it("reads the first step of the procedure", () => {
    expect(procedureLead(SKILLS[0]!.body)).toBe("Run pnpm test.");
    expect(procedureLead("# T\n\nOnly a **lead** line.\n")).toBe("Only a lead line.");
    expect(procedureLead("# T\n\n## Procedure\n\n## Next\n\nOther text.")).toBe("Other text.");
    expect(procedureLead("")).toBeNull();
  });

  it("finds the log lines that name the skill by id or by file name, and not a longer id", () => {
    expect(logMentions(SKILLS[0]!, LOG).map((entry) => entry.message)).toEqual(["Ran SKILL-001: all green.", "Followed run-tests before the close."]);
    expect(logMentions(SKILLS[1]!, LOG)).toEqual([]);
  });

  it("normalises the risk, the kind icon and the filters", () => {
    expect([riskOf(SKILLS[1]!), riskOf(skill("X", { risk: " Medium " })), riskOf(skill("X", { risk: "extreme" }))]).toEqual(["high", "medium", "unknown"]);
    expect([kindIcon("verification"), kindIcon("release"), kindIcon("migration"), kindIcon("other")]).toEqual(["check_circle", "download", "schema", "skills"]);
    expect(matchesFilter(SKILLS[2]!, { risks: [], kinds: [], status: "active" })).toBe(false);
    expect(matchesFilter(SKILLS[3]!, { risks: ["unknown"], kinds: ["general"], status: "all" })).toBe(true);
  });
});
