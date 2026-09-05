import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { WorkspacePreview } from "../components/Picker/WorkspacePreview";
import { TakeoverCard } from "../components/Pulse/TakeoverCard";
import { buildTakeoverPrompt } from "../lib/takeoverPrompt";
import { createMockWorkspaceState, renderWithWorkspace } from "../test/testUtils";
import type { StandardProjectInventory, WorkspaceInfo } from "../types";

const inventory: StandardProjectInventory = {
  milestones: [
    { id: "M-01", title: "Foundations", status: "done", specs: 2 },
    { id: "M-02", title: "Vertical slice", status: "active", specs: 0 },
  ],
  specs_by_state: [
    { family: "backlog", count: 1, note: "" },
    { family: "done", count: 2, note: "" },
    { family: "discarded", count: 1, note: "not converted" },
  ],
  specs_total: 3,
  carried: [
    { family: "knowledge", count: 2, note: "" },
    { family: "skills", count: 1, note: "" },
    { family: "design", count: 0, note: "" },
    { family: "reports", count: 1, note: "" },
  ],
  left_behind: [
    { family: "reviews", count: 1, note: "Lite has no reviews" },
    { family: "debts", count: 1, note: "Lite has no debts; distil what is still true into knowledge/" },
    { family: "handoffs", count: 1, note: "the log and the note replace them" },
  ],
  has_status: true,
  has_project: true,
};

function workspace(overrides: Partial<WorkspaceInfo>): WorkspaceInfo {
  return { ...createMockWorkspaceState().currentWorkspace!, ...overrides };
}

describe("standard project take-over (#23)", () => {
  it("offers the take-over with the inventory instead of a bare initialize", () => {
    const takeoverStandardProject = vi.fn().mockResolvedValue(undefined);
    const initializeWorkspaceKit = vi.fn();
    renderWithWorkspace(<WorkspacePreview appVersion="0.2.0" />, {
      state: { currentWorkspace: workspace({ health: "none", path: "E:/repo", name: "repo", standard_project: inventory }) },
      context: { takeoverStandardProject, initializeWorkspaceKit },
    });
    expect(screen.getByText("Take over as a Lite project?")).toBeVisible();
    expect(screen.queryByRole("button", { name: /Initialize LMBrain Lite kit/ })).toBeNull();
    expect(screen.getByText(/2 · M-01, M-02/)).toBeDefined();
    expect(screen.getByText("backlog 1 · done 2 · discarded 1")).toBeDefined();
    expect(screen.getByText("knowledge 2 · skills 1 · design 0 · reports 1")).toBeDefined();
    expect(screen.getByText("reviews 1 · debts 1 · handoffs 1")).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "Take over as a Lite project" }));
    expect(takeoverStandardProject).toHaveBeenCalledWith("E:/repo");
    expect(initializeWorkspaceKit).not.toHaveBeenCalled();
  });

  it("still offers a plain initialize for a repository without .lmbrain/", () => {
    renderWithWorkspace(<WorkspacePreview appVersion="0.2.0" />, {
      state: { currentWorkspace: workspace({ health: "none", standard_project: null }) },
    });
    expect(screen.getByRole("button", { name: /Initialize LMBrain Lite kit/ })).toBeDefined();
    expect(screen.queryByText("Take over as a Lite project?")).toBeNull();
  });

  it("offers the take-over prompt on Pulse only while the Lite roadmap is empty", () => {
    const showToast = vi.fn();
    const withArchive = workspace({ health: "ok", standard_project: inventory });
    const { unmount } = renderWithWorkspace(<TakeoverCard />, {
      state: { currentWorkspace: withArchive, roadmap: { title: "Roadmap", milestones: [], diagnostics: [] } },
      context: { showToast },
    });
    expect(screen.getByText("Taken over from LMBrain standard")).toBeVisible();
    expect(screen.getByText(/reviews \(1\), debts \(1\), handoffs \(1\)/)).toBeDefined();
    expect(screen.getByRole("button", { name: "Copy take-over prompt" })).toBeDefined();
    unmount();

    const converted = { title: "Roadmap", milestones: [{ id: "M-01" } as never], diagnostics: [] };
    const { container } = renderWithWorkspace(<TakeoverCard />, { state: { currentWorkspace: withArchive, roadmap: converted } });
    expect(container.textContent).toBe("");
  });

  it("builds a Lite-specific prompt that drives the tools and forbids inventing work", () => {
    const prompt = buildTakeoverPrompt({ projectPath: "E:\\repo", inventory });
    expect(prompt).toContain("Project path: E:/repo");
    expect(prompt).toContain("M-01 — Foundations · status done · 2 specs");
    expect(prompt).toContain("lite_milestone_create");
    expect(prompt).toContain("lite_task_add");
    expect(prompt).toContain("lite_note_set");
    expect(prompt).toContain("read the spec file itself, not just its title");
    expect(prompt).toContain("Do not invent a milestone");
    expect(prompt).toContain("Do not invent a task");
    expect(prompt).toContain("reviews (1): Lite has no reviews");
    expect(prompt).toContain("what you left behind and why");
    expect(prompt).toContain("Never write under `.lmbrain/`");
    // Nothing from the standard contract is named as something to read.
    expect(prompt).not.toContain("CONTRACT.md`");
    expect(prompt).not.toContain("QUALITY.md");
  });
});
