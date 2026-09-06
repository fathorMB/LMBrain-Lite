import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { SubagentRequests } from "../components/Sessions/SubagentRequests";
import { modelForTier, reworkRoute } from "../lib/subagents";
import { getSubagentSettings, subagentClose, subagentDecline, subagentDispatch } from "../lib/commands";
import { renderWithWorkspace } from "../test/testUtils";
import type { SessionInfo, SubagentRequest } from "../types";

vi.mock("../lib/commands", () => ({
  getSubagentSettings: vi.fn(),
  subagentDispatch: vi.fn(),
  subagentDecline: vi.fn(),
  subagentClose: vi.fn(),
}));

const pending: SubagentRequest = {
  id: "SA-01",
  task: "M-02/T-03",
  title: "Refresh-token rotation",
  name: "refresh-token-rotation",
  tier: "implementation",
  state: "pending",
  created: "2026-09-05T10:12",
  updated: "2026-09-05T10:12",
  by: "lead",
  files: ["src/auth/refresh.ts"],
  brief: "Rotate refresh tokens on every use.",
  done_when: "vitest passes.",
  queued: false,
  session_id: null,
  host: null,
  model: null,
  declined_reason: null,
  closed_reason: null,
  host_session_id: null,
  rework_of: null,
  route: null,
  context_reused: null,
  awaiting_review: false,
  worktree: null,
  worktree_requested: false,
  path: ".lmbrain-lite/subagents/SA-01.md",
  malformed: false,
};

const research: SubagentRequest = { ...pending, id: "SA-02", title: "Audit deps", name: "audit-deps", tier: "research", files: [] };

const subSession: SessionInfo = {
  id: "sess-sub",
  label: "sub:refresh-token-rotation",
  host: "claude",
  route: "native",
  model: "sonnet",
  status: "running",
  exit_code: null,
  subagent_request: "SA-01",
  host_session_id: null,
  worktree: null,
};

describe("SubagentRequests", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(getSubagentSettings).mockResolvedValue({ max_concurrent: 2 });
  });

  it("tiers resolve to cheap models and never to Opus", () => {
    expect(modelForTier("implementation")).toBe("sonnet");
    expect(modelForTier("mechanical")).toBe("haiku");
    expect(modelForTier("research")).toBe("haiku");
  });

  it("renders nothing while there are no requests: absence is the healthy state", () => {
    const { container } = renderWithWorkspace(<SubagentRequests />, { state: { subagentRequests: [] } });
    expect(container.querySelector(".lt-subagents")).toBeNull();
  });

  it("shows the pending card with task, tier, files, and the model the tier resolves to, then dispatches", async () => {
    vi.mocked(subagentDispatch).mockResolvedValue({ request: { ...pending, state: "dispatched" }, session_id: "sess-1", queued: false, detail: "opened" });
    const setActiveSession = vi.fn();
    const { context } = renderWithWorkspace(<SubagentRequests />, {
      state: { subagentRequests: [pending, research] },
      context: { setActiveSession },
    });

    expect(screen.getByText("Refresh-token rotation")).toBeVisible();
    expect(screen.getByText(/M-02\/T-03 · implementation · sub:refresh-token-rotation/)).toBeVisible();
    expect(screen.getByText("src/auth/refresh.ts")).toBeDefined();
    await screen.findByText(/0\/2 slots/);

    const model = screen.getByRole("combobox", { name: "Model for SA-01" }) as HTMLSelectElement;
    expect(model.value).toBe("sonnet");
    expect(Array.from(model.options).map((option) => option.value)).toEqual(["sonnet", "haiku"]);
    expect((screen.getByRole("combobox", { name: "Model for SA-02" }) as HTMLSelectElement).value).toBe("haiku");

    fireEvent.change(model, { target: { value: "haiku" } });
    fireEvent.click(screen.getByRole("button", { name: "Dispatch SA-01" }));
    await waitFor(() => expect(subagentDispatch).toHaveBeenCalledWith("SA-01", { host: "claude", model: "haiku" }, false));
    expect(setActiveSession).toHaveBeenCalledWith("sess-1");
    expect(context.refreshSubagents).toHaveBeenCalled();
    expect(context.refreshSessions).toHaveBeenCalled();
  });

  // #18: a dedicated worktree is an explicit choice on the card, never a
  // default, and a rework follows the original's worktree instead.
  it("offers a dedicated worktree on a derived branch, explicitly", async () => {
    vi.mocked(subagentDispatch).mockResolvedValue({ request: { ...pending, state: "dispatched", worktree: "agent-m-02-t-03-refresh-token-rotation" }, session_id: "sess-1", queued: false, detail: "opened" });
    renderWithWorkspace(<SubagentRequests />, { state: { subagentRequests: [pending] } });

    const checkbox = screen.getByRole("checkbox", { name: "Dedicated worktree for SA-01" }) as HTMLInputElement;
    expect(checkbox.checked).toBe(false);
    expect(screen.getByText("agent/m-02-t-03-refresh-token-rotation")).toBeDefined();
    fireEvent.click(checkbox);
    fireEvent.click(screen.getByRole("button", { name: "Dispatch SA-01" }));
    await waitFor(() => expect(subagentDispatch).toHaveBeenCalledWith("SA-01", { host: "claude", model: "sonnet" }, true));

    renderWithWorkspace(<SubagentRequests />, {
      state: { subagentRequests: [{ ...pending, id: "SA-03", rework_of: "SA-01", worktree: "agent-m-02-t-03-refresh-token-rotation" }] },
    });
    expect(screen.queryByRole("checkbox", { name: "Dedicated worktree for SA-03" })).toBeNull();
    expect(screen.getByText(/Runs in worktree/)).toBeDefined();
  });

  // #20: Diorama is a dispatch target, and the card says which host and which
  // model the dispatch will actually use before it is confirmed.
  it("dispatches to Diorama, in a worktree the rule requires, with no model to choose", async () => {
    vi.mocked(subagentDispatch).mockResolvedValue({ request: { ...pending, state: "dispatched" }, session_id: "sess-1", queued: false, detail: "opened" });
    renderWithWorkspace(<SubagentRequests />, { state: { subagentRequests: [pending] } });

    expect(screen.getByText(/Dispatches on Claude Code · sonnet/)).toBeDefined();
    fireEvent.change(screen.getByRole("combobox", { name: "Host for SA-01" }), { target: { value: "diorama" } });

    // The engine is Diorama's, so there is no model to pick; the tier is said
    // to be informational rather than left looking like a choice.
    expect(screen.queryByRole("combobox", { name: "Model for SA-01" })).toBeNull();
    expect(screen.getByText(/tier stays informational on Diorama/)).toBeDefined();
    expect(screen.getByText(/Dispatches on Diorama · its configured engine/)).toBeDefined();

    // The worktree is not a choice here: it is where the one-level dispatch
    // rule lives for this host.
    const checkbox = screen.getByRole("checkbox", { name: "Dedicated worktree for SA-01" }) as HTMLInputElement;
    expect(checkbox.checked).toBe(true);
    expect(checkbox.disabled).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Dispatch SA-01" }));
    await waitFor(() => expect(subagentDispatch).toHaveBeenCalledWith("SA-01", { host: "diorama" }, true));
  });

  it("refuses a Diorama rework whose original ran in the main tree, and says why", () => {
    renderWithWorkspace(<SubagentRequests />, {
      state: { subagentRequests: [{ ...pending, id: "SA-04", rework_of: "SA-01", worktree: null }] },
    });

    fireEvent.change(screen.getByRole("combobox", { name: "Host for SA-04" }), { target: { value: "diorama" } });
    expect(screen.getByText(/ran in the main tree, so this rework cannot go to Diorama/)).toBeDefined();
    expect(screen.getByRole("button", { name: "Dispatch SA-04" })).toHaveProperty("disabled", true);
  });

  it("declines with a reason that is written back for the lead", async () => {
    vi.mocked(subagentDecline).mockResolvedValue({ ...pending, state: "declined", declined_reason: "Not now" });
    renderWithWorkspace(<SubagentRequests />, { state: { subagentRequests: [pending] } });

    fireEvent.click(screen.getByRole("button", { name: "Decline SA-01" }));
    const confirm = screen.getByRole("button", { name: "Confirm decline" });
    expect(confirm).toHaveProperty("disabled", true);
    fireEvent.change(screen.getByRole("textbox", { name: "Reason for declining SA-01" }), { target: { value: "Not now" } });
    fireEvent.click(confirm);
    await waitFor(() => expect(subagentDecline).toHaveBeenCalledWith("SA-01", "Not now"));
  });

  it("says why a request waits when every slot is taken, and shows queued requests as queued", async () => {
    vi.mocked(getSubagentSettings).mockResolvedValue({ max_concurrent: 1 });
    vi.mocked(subagentDispatch).mockResolvedValue({ request: { ...research, queued: true }, session_id: null, queued: true, detail: "1 of 1 slots in use" });
    const showToast = vi.fn();
    renderWithWorkspace(<SubagentRequests />, {
      state: { subagentRequests: [{ ...pending, state: "dispatched", session_id: "sess-sub" }, research], sessions: [subSession] },
      context: { showToast },
    });

    await screen.findByText(/1\/1 slots/);
    expect(screen.getByText(/Every sub-agent slot is in use \(cap 1\)/)).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Dispatch SA-02" }));
    await waitFor(() => expect(showToast).toHaveBeenCalledWith("1 of 1 slots in use"));

    renderWithWorkspace(<SubagentRequests />, { state: { subagentRequests: [{ ...research, queued: true, model: "haiku" }] } });
    expect(screen.getByText("queued")).toBeVisible();
    expect(screen.getByText(/Queued on haiku/)).toBeVisible();
    expect(screen.getByRole("button", { name: "Withdraw SA-02" })).toBeDefined();
  });

  it("lists dispatched requests with their session and closes them", async () => {
    vi.mocked(subagentClose).mockResolvedValue({ ...pending, state: "closed" });
    const setActiveSession = vi.fn();
    renderWithWorkspace(<SubagentRequests />, {
      state: { subagentRequests: [{ ...pending, state: "dispatched", session_id: "sess-sub", host: "claude", model: "sonnet" }], sessions: [subSession] },
      context: { setActiveSession },
    });

    expect(screen.getByText("dispatched")).toBeVisible();
    expect(screen.getByText(/sub:refresh-token-rotation · claude · sonnet · running/)).toBeVisible();
    fireEvent.click(screen.getByRole("button", { name: "Open session" }));
    expect(setActiveSession).toHaveBeenCalledWith("sess-sub");
    fireEvent.click(screen.getByRole("button", { name: "Close SA-01" }));
    await waitFor(() => expect(subagentClose).toHaveBeenCalledWith("SA-01"));
  });

  // #22: the card says where a rework will go before the operator confirms,
  // and never lets a fresh session pass for the old one.
  it("states the rework route before dispatch and flags context that is not reused", () => {
    const original: SubagentRequest = { ...pending, state: "dispatched", session_id: "sess-sub", host: "claude", host_session_id: "sess-sub", awaiting_review: true };
    const rework: SubagentRequest = { ...pending, id: "SA-03", title: "Rework: Refresh-token rotation", brief: "Reject reused tokens.", rework_of: "SA-01" };
    expect(reworkRoute(original, [subSession])).toBe("live");
    expect(reworkRoute(original, [{ ...subSession, status: "exited" }])).toBe("resumed");
    expect(reworkRoute({ ...original, host_session_id: null }, [])).toBe("fresh");

    const { unmount } = renderWithWorkspace(<SubagentRequests />, { state: { subagentRequests: [original, rework], sessions: [subSession] } });
    expect(screen.getByText("awaiting review")).toBeVisible();
    expect(screen.getByText(/Rework of SA-01 · Route 1/)).toBeVisible();
    unmount();

    renderWithWorkspace(<SubagentRequests />, { state: { subagentRequests: [{ ...original, state: "closed", host_session_id: null }, rework], sessions: [] } });
    const fresh = screen.getByText(/Rework of SA-01 · Route 3/);
    expect(fresh.textContent).toContain("context NOT reused");
    expect(fresh.className).toContain("lt-subagent-route--fresh");
  });

  it("shows the route a dispatched rework actually took", () => {
    renderWithWorkspace(<SubagentRequests />, {
      state: { subagentRequests: [{ ...pending, id: "SA-03", state: "dispatched", rework_of: "SA-01", route: "fresh", context_reused: false, session_id: "sess-sub" }], sessions: [subSession] },
    });
    expect(screen.getByText(/Route 3 · fresh session, context NOT reused/)).toBeVisible();
  });

  it("keeps settled requests out of the way with their reason", () => {
    renderWithWorkspace(<SubagentRequests />, {
      state: { subagentRequests: [{ ...pending, state: "declined", declined_reason: "Milestone is parked" }] },
    });
    expect(screen.getByText("1 settled")).toBeDefined();
    expect(screen.getByText("Milestone is parked")).toBeDefined();
    expect(screen.queryByRole("button", { name: /Dispatch/ })).toBeNull();
  });
});
