import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { FeedbackView } from "../components/Feedback/FeedbackView";
import { compareVersions, matrix, sortNotes, versionTimeline } from "../components/Feedback/model";
import { getKitFeedback, saveTextFile } from "../lib/commands";
import { save } from "@tauri-apps/plugin-dialog";
import type { KitFeedbackNote, KitFeedbackReport } from "../types";

vi.mock("../lib/commands", () => ({
  getKitFeedback: vi.fn(),
  saveTextFile: vi.fn(),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: vi.fn(),
}));

const note = (id: string, version: string, category: string, severity: string, timestamp: string, summary: string, extra: Partial<KitFeedbackNote> = {}): KitFeedbackNote => ({
  id, timestamp, lmbrain_version: version, category, severity, summary, observed_behavior: `${summary}: observed`, expected_behavior: `${summary}: expected`,
  impact: "Some impact", evidence: "tool call and error", workaround: null, suggested_improvement: null, related_note: null, actor: "lead", ...extra,
});

const report: KitFeedbackReport = {
  schema_version: "1",
  path: ".lmbrain-lite/reports/lmbrain-kit-feedback.md",
  updated: "2026-07-31",
  total: 4,
  open: 3,
  resolved: 1,
  counts_by_category: { usability: 2, compatibility: 1, bug: 1 },
  counts_by_severity: { high: 2, medium: 2 },
  notes: [
    note("KIT-NOTE-001", "3.1.4", "usability", "medium", "2026-07-30", "Current note", { workaround: "Edit by hand." }),
    note("KIT-NOTE-002", "3.1.3", "compatibility", "high", "2026-07-29", "Older note"),
    note("KIT-NOTE-003", "3.1.4", "usability", "medium", "2026-07-28", "Second current note"),
    note("KIT-NOTE-004", "3.1.3", "bug", "high", "2026-07-20", "Fixed note"),
  ],
  resolutions: [
    { note_id: "KIT-NOTE-004", kind: "resolved", version: "3.1.4", reference: "#12", timestamp: "2026-07-25", actor: "lead" },
    { note_id: "KIT-NOTE-002", kind: "reconfirmed", version: "3.1.4", reference: null, timestamp: "2026-07-26", actor: "lead" },
  ],
  note_statuses: [
    { note_id: "KIT-NOTE-001", status: "open", resolved_in: null, reconfirmed_in: [] },
    { note_id: "KIT-NOTE-002", status: "open", resolved_in: null, reconfirmed_in: ["3.1.4"] },
    { note_id: "KIT-NOTE-003", status: "open", resolved_in: null, reconfirmed_in: [] },
    { note_id: "KIT-NOTE-004", status: "resolved", resolved_in: "3.1.4", reconfirmed_in: [] },
  ],
};

const shownNotes = () => screen.queryAllByRole("article").map((card) => card.getAttribute("aria-label")?.split(":")[0]);

describe("Kit Feedback (#45)", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it("shows the KPI row: open, resolved, high severity and versions affected", async () => {
    vi.mocked(getKitFeedback).mockResolvedValue(report);
    render(<FeedbackView />);
    expect((await screen.findByText("Open")).closest(".lt-kpi")).toHaveTextContent("3");
    expect(screen.getByText("Resolved").closest(".lt-kpi")).toHaveTextContent("1");
    expect(screen.getByText("High severity").closest(".lt-kpi")).toHaveTextContent("1");
    expect(screen.getByText("Versions affected").closest(".lt-kpi")).toHaveTextContent("2");
  });

  it("filters the notes from a cell of the severity × category matrix", async () => {
    vi.mocked(getKitFeedback).mockResolvedValue(report);
    render(<FeedbackView />);
    const grid = await screen.findByRole("group", { name: /^Severity by category: 4 notes/ });
    const cell = within(grid).getByRole("button", { name: "medium usability: 2 notes" });
    fireEvent.click(cell);
    expect(cell).toHaveAttribute("aria-pressed", "true");
    expect(shownNotes()).toEqual(["KIT-NOTE-001", "KIT-NOTE-003"]);
    fireEvent.click(cell);
    expect(shownNotes()).toHaveLength(4);
  });

  it("shows the notes per version and filters by a version", async () => {
    vi.mocked(getKitFeedback).mockResolvedValue(report);
    render(<FeedbackView />);
    const timeline = await screen.findByRole("group", { name: "Notes by LMBrain version: 4 found over 2 versions, 1 resolved" });
    const latest = within(timeline).getByRole("button", { name: "v3.1.4: 2 found (2 open), 1 resolved in this version" });
    fireEvent.click(latest);
    expect(shownNotes()).toEqual(["KIT-NOTE-001", "KIT-NOTE-003"]);
  });

  it("composes the chips and the search", async () => {
    vi.mocked(getKitFeedback).mockResolvedValue(report);
    render(<FeedbackView />);
    await screen.findByText("Current note");
    fireEvent.click(within(screen.getByRole("group", { name: "Version" })).getByRole("button", { name: /v3\.1\.4/ }));
    fireEvent.click(within(screen.getByRole("group", { name: "Category" })).getByRole("button", { name: /usability/ }));
    fireEvent.change(screen.getByLabelText("Search feedback"), { target: { value: "second" } });
    expect(shownNotes()).toEqual(["KIT-NOTE-003"]);
    fireEvent.change(screen.getByLabelText("Search feedback"), { target: { value: "" } });
    fireEvent.click(within(screen.getByRole("group", { name: "State" })).getByRole("button", { name: /resolved/ }));
    expect(screen.getByText("No feedback matches these filters")).toBeDefined();
  });

  it("makes a note readable on its own, with observed and expected side by side and the resolution", async () => {
    vi.mocked(getKitFeedback).mockResolvedValue(report);
    render(<FeedbackView />);
    const current = await screen.findByRole("article", { name: "KIT-NOTE-001: Current note" });
    expect(within(current).getByRole("region", { name: "Observed" })).toHaveTextContent("Current note: observed");
    expect(within(current).getByRole("region", { name: "Expected" })).toHaveTextContent("Current note: expected");
    expect(within(current).getByText("Workaround")).toBeDefined();
    const fixed = screen.getByRole("article", { name: "KIT-NOTE-004: Fixed note" });
    expect(fixed).toHaveTextContent("Resolved in v3.1.4 · #12");
    expect(screen.getByRole("article", { name: "KIT-NOTE-002: Older note" })).toHaveTextContent("Still there in v3.1.4");
    // Open notes first, the most serious first.
    expect(shownNotes()).toEqual(["KIT-NOTE-002", "KIT-NOTE-001", "KIT-NOTE-003", "KIT-NOTE-004"]);
  });

  it("offers all-items and version-specific read-only JSON exports", async () => {
    vi.mocked(getKitFeedback).mockResolvedValue(report);
    vi.mocked(save).mockResolvedValue("C:/Exports/lmbrain-kit-feedback-v3.1.4.json");
    vi.mocked(saveTextFile).mockResolvedValue(undefined);
    render(<FeedbackView />);

    await waitFor(() => expect(screen.getByText("Current note")).toBeDefined());
    fireEvent.click(screen.getByRole("button", { name: "Export feedback" }));
    expect(screen.getByRole("button", { name: "Download all items" })).toBeDefined();
    expect(screen.getByRole("button", { name: "Download v3.1.4" })).toBeDefined();
    expect(screen.getByRole("button", { name: "Download v3.1.3" })).toBeDefined();

    fireEvent.click(screen.getByRole("button", { name: "Download v3.1.4" }));
    await waitFor(() => expect(saveTextFile).toHaveBeenCalledTimes(1));
    expect(save).toHaveBeenCalledWith({
      defaultPath: "lmbrain-kit-feedback-v3.1.4.json",
      filters: [{ name: "JSON", extensions: ["json"] }],
    });
    expect(vi.mocked(saveTextFile).mock.calls[0]![0]).toBe("C:/Exports/lmbrain-kit-feedback-v3.1.4.json");
    expect(vi.mocked(saveTextFile).mock.calls[0]![1]).toContain('"lmbrain_version": "3.1.4"');
    expect(screen.queryByRole("button", { name: "Download all items" })).toBeNull();
  });

  it("explains when the lead records a note", async () => {
    vi.mocked(getKitFeedback).mockResolvedValue({ ...report, total: 0, open: 0, resolved: 0, notes: [], resolutions: [], note_statuses: [], counts_by_category: {}, counts_by_severity: {} });
    render(<FeedbackView />);
    expect(await screen.findByText("No kit feedback yet")).toBeDefined();
    expect(screen.getByText("lmbrain_feedback_record")).toBeDefined();
    expect(screen.queryByRole("button", { name: "Export feedback" })).toBeNull();
  });
});

describe("Kit Feedback model", () => {
  it("orders the matrix and counts each pair", () => {
    const grid = matrix(report.notes);
    expect(grid.severities).toEqual(["high", "medium"]);
    expect(grid.categories).toEqual(["bug", "usability", "compatibility"]);
    expect(grid.cells.find((cell) => cell.severity === "medium" && cell.category === "usability")?.count).toBe(2);
    expect(grid.max).toBe(2);
  });

  it("builds the version timeline with what each version found and fixed", () => {
    expect(versionTimeline(report)).toEqual([
      { version: "3.1.3", open: 1, resolved: 1, fixed: 0 },
      { version: "3.1.4", open: 2, resolved: 0, fixed: 1 },
    ]);
    expect(compareVersions("3.1.10", "3.1.9")).toBeGreaterThan(0);
  });

  it("sorts the open notes first, then by severity and date", () => {
    expect(sortNotes(report.notes, report.note_statuses).map((item) => item.id)).toEqual(["KIT-NOTE-002", "KIT-NOTE-001", "KIT-NOTE-003", "KIT-NOTE-004"]);
  });
});
