import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { getWikiPage } from "../lib/commands";
import { ProjectPulse } from "../components/Pulse/ProjectPulse";

const workspace = vi.hoisted(() => ({
  state: { currentWorkspace: { path: "/project" }, pulseData: {
    note: null as null | { text: string; by: string; updated: string },
    active_milestone: null, next_milestone: null, diagnostics: [], recent_log: [], blocked_tasks: [],
    project: "Project", milestones: [], progress: 0, done_tasks: 0, total_tasks: 0,
  } },
  approveMilestone: vi.fn(), navigateTo: vi.fn(), setWikiPage: vi.fn(), showToast: vi.fn(),
}));
vi.mock("../hooks/useWorkspace", () => ({ useWorkspace: () => workspace }));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../lib/commands", () => ({
  PEERING_EVENT: "peering-changed",
  getPeeringDigest: vi.fn().mockResolvedValue({ mode: "off" }),
  getInsights: vi.fn().mockResolvedValue({ activity: { buckets: [] } }),
  getProjectLog: vi.fn().mockResolvedValue([]),
  getMcpStatus: vi.fn().mockResolvedValue(null),
  getWikiTree: vi.fn().mockResolvedValue({ root: { name: "root", path: "", kind: "directory", children: [
    { name: "Guide.md", path: "wiki/Guide.md", kind: "file", children: [] },
  ] } }),
  getWikiPage: vi.fn().mockResolvedValue({ path: "wiki/Guide.md", body: "Guide" }),
}));

describe("Pulse agent note", () => {
  beforeEach(() => {
    workspace.state.pulseData.note = null;
    vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(84);
    vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockImplementation(function (this: HTMLElement) {
      return (this.textContent?.length ?? 0) > 200 ? 420 : 21;
    });
  });
  it("shows the empty state without an expand control", () => {
    render(<ProjectPulse />);
    expect(screen.getByText(/No note\./)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Read full note" })).toBeNull();
  });
  it("shows a short note and metadata without expansion", async () => {
    workspace.state.pulseData.note = { text: "Ready for review.", by: "lead", updated: "2026-09-05" };
    render(<ProjectPulse />);
    expect(screen.getByText("Ready for review.")).toBeVisible();
    await waitFor(() => expect(screen.queryByRole("button", { name: "Read full note" })).toBeNull());
    expect(screen.getByText("by lead · 2026-09-05")).toBeVisible();
  });
  it("renders Markdown safely in the preview and expanded note", async () => {
    const text = "**Headline** with `identifier`\n\n- First\n- Second\n\n```ts\nconst value = 1;\n```\n\n[Docs](https://example.com)\n\n" + "More context. ".repeat(30);
    workspace.state.pulseData.note = { text, by: "lead", updated: "2026-09-05" };
    const { container } = render(<ProjectPulse />);
    const preview = container.querySelector(".lt-note-preview")!;
    expect(preview.textContent).not.toContain("**");
    expect(preview.textContent).not.toContain("`");
    expect(preview.querySelector("strong")).toHaveTextContent("Headline");
    expect(preview.querySelector("code")).toHaveTextContent("identifier");
    fireEvent.click(await screen.findByRole("button", { name: "Read full note" }));
    const dialog = screen.getByRole("dialog");
    expect(dialog.querySelector("strong")).toHaveTextContent("Headline");
    expect(within(dialog).getAllByRole("listitem")).toHaveLength(2);
    expect(dialog.querySelector("pre")).toHaveTextContent("const value = 1;");
    expect(within(dialog).getByRole("link", { name: "Docs" })).toHaveAttribute("href", "https://example.com");
  });
  it("resolves and navigates wikilinks in both preview and full note", async () => {
    workspace.state.pulseData.note = { text: "Read [[Guide|the guide]]. " + "Context. ".repeat(40), by: "lead", updated: "2026-09-05" };
    const { container } = render(<ProjectPulse />);
    await screen.findByRole("button", { name: "Read full note" });
    await screen.findByRole("button", { name: "Navigate to Guide" });
    expect(container.querySelector(".lt-note-preview")?.textContent).not.toContain("[[");
    fireEvent.click(screen.getByRole("button", { name: "Navigate to Guide" }));
    await waitFor(() => expect(getWikiPage).toHaveBeenCalledWith("/project/wiki/Guide.md"));
    expect(workspace.navigateTo).toHaveBeenCalledWith("wiki");
    expect(workspace.setWikiPage).toHaveBeenCalledWith({ path: "wiki/Guide.md", body: "Guide" });
    fireEvent.click(await screen.findByRole("button", { name: "Read full note" }));
    fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Navigate to Guide" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });
  it("does not render executable agent content", () => {
    workspace.state.pulseData.note = { text: "<script>alert(1)</script> [unsafe](javascript:alert(1))", by: "lead", updated: "2026-09-05" };
    const { container } = render(<ProjectPulse />);
    expect(container.querySelector("script")).toBeNull();
    expect(container.querySelector('a[href^="javascript:"]')).toBeNull();
  });
  it.each(["escape", "button", "backdrop"])("expands a 2000-character note and closes via %s with focus restored", async (method) => {
    const text = "Full hand-off note. ".repeat(110).slice(0, 2000);
    workspace.state.pulseData.note = { text, by: "lead", updated: "2026-09-05" };
    const { container } = render(<ProjectPulse />);
    expect(container.querySelector(".lt-pulse-note")).not.toBeNull();
    expect(container.querySelector(".lt-note-preview")).toHaveTextContent(text.trim());
    const expand = await screen.findByRole("button", { name: "Read full note" });
    expand.focus();
    fireEvent.click(expand);
    const dialog = screen.getByRole("dialog", { name: "Agent note" });
    expect(within(dialog).getByText(text.trim())).toBeVisible();
    expect(within(dialog).getByText("by lead · 2026-09-05")).toBeVisible();
    if (method === "escape") fireEvent.keyDown(window, { key: "Escape" });
    if (method === "button") fireEvent.click(within(dialog).getByRole("button", { name: "Close modal" }));
    if (method === "backdrop") fireEvent.mouseDown(dialog.parentElement!);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(expand).toHaveFocus();
  });
});
