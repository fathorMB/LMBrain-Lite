import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { DreamsView } from "../components/Dreams/DreamsView";
import { artifactLink, columnOf, confidenceLevel, matchesFilter, planPrompt, preview } from "../components/Dreams/model";
import { takeCodeAnalysisFile } from "../components/CodeAnalysis/target";
import { takeRoadmapTarget } from "../components/Roadmap/target";
import { renderWithWorkspace } from "../test/testUtils";
import type { Dream } from "../types";

vi.mock("../lib/commands", () => ({ getWikiTree: vi.fn(), getWikiPage: vi.fn() }));

function dream(id: string, extra: Partial<Dream> = {}): Dream {
  return {
    id, title: `Title ${id}`, status: "captured", classification: "design-debt", confidence: "high", area: "journal",
    related_artifacts: [], context_digest: "sha256:abc", created: "2026-08-12", updated: "2026-08-13",
    body: "## Rationale\n\n**Readable** long-form content with a [reference](https://example.com).", path: `.lmbrain-lite/dreams/captured/${id}.md`, malformed: false,
    ...extra,
  };
}

const DREAMS = [
  dream("DREAM-001", { related_artifacts: ["src/auth/refresh.ts", "M-02/T-06", "knowledge/architecture.md", "ADR-7"] }),
  dream("DREAM-002", { status: "triaged", classification: "technical-debt", confidence: "low", area: "api" }),
  dream("DREAM-003", { status: "promoted", confidence: "medium", area: null }),
  dream("DREAM-004", { status: "discarded" }),
  dream("DREAM-005", { status: "unknown", malformed: true, classification: "unknown", confidence: "unknown", body: "" }),
];

const writeText = vi.fn().mockResolvedValue(undefined);

describe("Dream Journal (#44)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    takeRoadmapTarget();
    takeCodeAnalysisFile();
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  });

  it("puts the dreams on a board by status, with a column for records that need repair", () => {
    renderWithWorkspace(<DreamsView />, { state: { dreams: DREAMS } });
    expect(screen.getByRole("region", { name: "Captured: 1" })).toBeDefined();
    expect(screen.getByRole("region", { name: "Triaged: 1" })).toBeDefined();
    expect(screen.getByRole("region", { name: "Promoted: 1" })).toBeDefined();
    expect(screen.getByRole("region", { name: "Discarded: 1" })).toBeDefined();
    const repair = screen.getByRole("region", { name: "Needs repair: 1" });
    expect(within(repair).getByRole("button", { name: /Open DREAM-005/ })).toBeDefined();
    expect(screen.queryByRole("button", { name: /^(promote|discard|triage|delete|edit)\b/i })).toBeNull();
  });

  it("shows the confidence as a meter and as the strength of the glow", () => {
    renderWithWorkspace(<DreamsView />, { state: { dreams: DREAMS } });
    const strong = screen.getByRole("button", { name: /Open DREAM-001/ });
    expect(strong).toHaveClass("lt-dream-card--c3");
    expect(within(strong).getByRole("img", { name: "high confidence" })).toBeDefined();
    expect(screen.getByRole("button", { name: /Open DREAM-002/ })).toHaveClass("lt-dream-card--c1");
    expect(within(screen.getByRole("button", { name: /Open DREAM-005/ })).getByRole("img", { name: "confidence unknown" })).toBeDefined();
  });

  it("filters with chips and switches to a list", () => {
    renderWithWorkspace(<DreamsView />, { state: { dreams: DREAMS } });
    fireEvent.click(within(screen.getByRole("group", { name: "Confidence" })).getByRole("button", { name: /^low/ }));
    expect(screen.getAllByRole("button", { name: /^Open DREAM-/ }).map((card) => card.getAttribute("aria-label"))).toEqual(["Open DREAM-002: Title DREAM-002"]);
    fireEvent.click(within(screen.getByRole("group", { name: "Confidence" })).getByRole("button", { name: /^low/ }));
    fireEvent.click(within(screen.getByRole("group", { name: "Area" })).getByRole("button", { name: /^api/ }));
    fireEvent.click(screen.getByRole("button", { name: "List" }));
    expect(screen.queryByRole("region", { name: /Captured/ })).toBeNull();
    expect(screen.getAllByRole("button", { name: /^Open DREAM-/ })).toHaveLength(1);
    fireEvent.click(within(screen.getByRole("group", { name: "Kind" })).getByRole("button", { name: /^design debt/ }));
    expect(screen.getByText("No dreams match these filters")).toBeDefined();
  });

  it("opens the record with its Markdown, its links and its provenance", () => {
    const { context } = renderWithWorkspace(<DreamsView />, { state: { dreams: DREAMS } });
    fireEvent.click(screen.getByRole("button", { name: /Open DREAM-001/ }));
    const drawer = screen.getByRole("complementary", { name: "DREAM-001 Title DREAM-001" });
    expect(within(drawer).getByRole("heading", { name: "Rationale" })).toBeDefined();
    expect(within(drawer).getByRole("link", { name: "reference" })).toBeDefined();
    expect(within(drawer).getByText("sha256:abc")).toBeDefined();
    expect(within(drawer).getByText("ADR-7")).toBeDefined();

    fireEvent.click(within(drawer).getByRole("button", { name: "src/auth/refresh.ts. Open in Code analysis" }));
    expect(context.navigateTo).toHaveBeenCalledWith("code-analysis");
    expect(takeCodeAnalysisFile()).toBe("src/auth/refresh.ts");

    fireEvent.click(within(drawer).getByRole("button", { name: "M-02/T-06. Open on the Roadmap" }));
    expect(context.navigateTo).toHaveBeenCalledWith("roadmap");
    expect(takeRoadmapTarget()).toEqual({ milestone: "M-02", task: "T-06" });

    fireEvent.keyDown(drawer, { key: "Escape" });
    expect(screen.queryByRole("complementary", { name: /DREAM-001/ })).toBeNull();
  });

  it("copies a prompt that asks the lead to plan the dream", async () => {
    const { context } = renderWithWorkspace(<DreamsView />, { state: { dreams: DREAMS } });
    fireEvent.click(screen.getByRole("button", { name: /Open DREAM-001/ }));
    fireEvent.click(screen.getByRole("button", { name: /Ask the lead to plan this/ }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(expect.stringContaining("Read the dream DREAM-001 at .lmbrain-lite/dreams/captured/DREAM-001.md")));
    expect(context.showToast).toHaveBeenCalledWith("Prompt copied. Paste it to the lead.");
  });

  it("explains dreaming when the journal is empty", () => {
    renderWithWorkspace(<DreamsView />, { state: { dreams: [] } });
    expect(screen.getByText("No dreams yet")).toBeDefined();
    expect(screen.getByText("only when you invite it")).toBeDefined();
    expect(screen.getByText(/zero records/)).toBeDefined();
  });
});

describe("Dream Journal model", () => {
  it("tells where a related artifact leads", () => {
    expect(artifactLink("M-02/T-06")).toEqual({ kind: "roadmap", label: "M-02/T-06", milestone: "M-02", task: "T-06" });
    expect(artifactLink("M-03")).toMatchObject({ kind: "roadmap", milestone: "M-03", task: null });
    expect(artifactLink("./src/app.tsx")).toEqual({ kind: "code", label: "./src/app.tsx", path: "src/app.tsx" });
    expect(artifactLink("knowledge/glossary.md")).toEqual({ kind: "wiki", label: "knowledge/glossary.md", target: "glossary" });
    expect(artifactLink("[[architecture]]")).toMatchObject({ kind: "wiki", target: "architecture" });
    expect(artifactLink("SPEC-070")).toEqual({ kind: "text", label: "SPEC-070" });
  });

  it("places, levels and filters the dreams", () => {
    expect(columnOf(DREAMS[0]!)).toBe("captured");
    expect(columnOf(DREAMS[4]!)).toBe("other");
    expect([confidenceLevel("low"), confidenceLevel("medium"), confidenceLevel("high"), confidenceLevel("x")]).toEqual([1, 2, 3, 0]);
    expect(matchesFilter(DREAMS[1]!, { kinds: ["technical-debt"], areas: ["api"], confidences: [] })).toBe(true);
    expect(matchesFilter(DREAMS[1]!, { kinds: [], areas: [], confidences: ["high"] })).toBe(false);
  });

  it("keeps names with underscores in the preview and writes a prompt that leaves the plan to the lead", () => {
    expect(preview("## Why\n\n`token_reused` is **written** in [three](x) places.")).toBe("token_reused is written in three places.");
    expect(preview("")).toBe("No readable rationale.");
    const prompt = planPrompt(DREAMS[0]!);
    expect(prompt).toContain("wait for my approval before you write it");
    expect(prompt).toContain("set the dream to promoted");
  });
});
