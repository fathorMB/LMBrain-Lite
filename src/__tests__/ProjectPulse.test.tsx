import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { ProjectPulse } from "../components/Pulse/ProjectPulse";

const workspace = vi.hoisted(() => ({
  state: { pulseData: {
    note: null as null | { text: string; by: string; updated: string },
    active_milestone: null, next_milestone: null, diagnostics: [], recent_log: [], blocked_tasks: [],
  } },
  approveMilestone: vi.fn(), navigateTo: vi.fn(),
}));
vi.mock("../hooks/useWorkspace", () => ({ useWorkspace: () => workspace }));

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
  it.each(["escape", "button", "backdrop"])("expands a 2000-character note and closes via %s with focus restored", async (method) => {
    const text = "Full hand-off note. ".repeat(110).slice(0, 2000);
    workspace.state.pulseData.note = { text, by: "lead", updated: "2026-09-05" };
    const { container } = render(<ProjectPulse />);
    expect(container.querySelector(".lt-g3")?.children).toHaveLength(3);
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
