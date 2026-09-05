import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { UpdateBadge } from "../components/Updates/UpdateBadge";
import { UpdatesPanel } from "../components/Updates/UpdatesPanel";
import { blockerMessage, check, install, resetUpdateState } from "../lib/updates";
import { checkForUpdate, installUpdate } from "../lib/commands";
import type { UpdateBlocker, UpdateStatus } from "../types";

vi.mock("../lib/commands", () => ({
  checkForUpdate: vi.fn(),
  installUpdate: vi.fn(),
  getUpdateSettings: vi.fn().mockResolvedValue({ check_on_launch: true, last_checked: null }),
  setUpdateCheckOnLaunch: vi.fn().mockResolvedValue({ check_on_launch: false, last_checked: null }),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));

const current: UpdateStatus = {
  current_version: "0.1.2",
  available_version: null,
  notes: null,
  pub_date: null,
  blocked_by: null,
  checked_at: "2026-09-05T12:00:00.000Z",
  check_on_launch: true,
};
const available: UpdateStatus = {
  ...current,
  available_version: "0.1.3",
  notes: "### Fixed\n\n- A real bug",
};

function Switch({ checked, label, onChange }: { checked: boolean; disabled?: boolean; onChange: (next: boolean) => void; label: string }) {
  return (
    <button type="button" role="switch" aria-checked={checked} onClick={() => onChange(!checked)}>
      {label}
    </button>
  );
}

describe("update badge in the title bar", () => {
  beforeEach(() => {
    resetUpdateState();
    vi.mocked(checkForUpdate).mockReset();
    vi.mocked(installUpdate).mockReset();
  });

  it("renders nothing before a check has run", () => {
    const { container } = render(<UpdateBadge />);
    expect(container).toBeEmptyDOMElement();
  });

  it("stays absent when the app is current, rather than saying so", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(current);
    const { container } = render(<UpdateBadge />);
    await check();
    expect(container).toBeEmptyDOMElement();
  });

  it("stays absent when the check is blocked", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue({ ...current, blocked_by: "no-token" });
    const { container } = render(<UpdateBadge />);
    await check();
    expect(container).toBeEmptyDOMElement();
  });

  it("names the target version in the label, not only in colour", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(available);
    render(<UpdateBadge />);
    await check();
    const button = await screen.findByRole("button", { name: "Install update to version 0.1.3" });
    expect(button).toHaveTextContent("Update to 0.1.3");
  });

  it("cannot be triggered twice while installing", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(available);
    let release: () => void = () => {};
    vi.mocked(installUpdate).mockImplementation(() => new Promise<void>((resolve) => (release = resolve)));
    render(<UpdateBadge />);
    await check();
    const button = await screen.findByRole("button", { name: /Install update/ });
    fireEvent.click(button);
    await waitFor(() => expect(screen.getByRole("button", { name: /Installing/ })).toBeDisabled());
    fireEvent.click(screen.getByRole("button", { name: /Installing/ }));
    expect(installUpdate).toHaveBeenCalledTimes(1);
    release();
  });
});

describe("Updates panel", () => {
  beforeEach(() => {
    resetUpdateState();
    vi.mocked(checkForUpdate).mockReset();
    vi.mocked(installUpdate).mockReset();
  });

  it("shows installed and available versions and the last check", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(available);
    render(<UpdatesPanel Switch={Switch} />);
    await screen.findByText("0.1.2");
    expect(screen.getByText("0.1.3")).toBeVisible();
    expect(screen.getByRole("button", { name: /Install 0\.1\.3/ })).toBeVisible();
  });

  it("reports being up to date instead of leaving the field blank", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(current);
    render(<UpdatesPanel Switch={Switch} />);
    expect(await screen.findByText("Up to date")).toBeVisible();
    expect(screen.queryByRole("button", { name: /Install/ })).toBeNull();
  });

  it("renders the release notes as Markdown before the install", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(available);
    const { container } = render(<UpdatesPanel Switch={Switch} />);
    await screen.findByText("0.1.3");
    await waitFor(() => expect(container.querySelector(".lt-updates-notes strong, .lt-updates-notes h3")).not.toBeNull());
    expect(container.querySelector(".lt-updates-notes")?.textContent).not.toContain("###");
  });

  it.each<[UpdateBlocker, RegExp]>([
    ["no-token", /Add one under Settings/],
    ["token-rejected", /Replace it under Settings/],
    ["no-access", /cannot see the release repository/],
    ["offline", /could not be reached/],
    ["no-release", /no published release/],
    ["no-manifest", /no update manifest/],
    ["unsupported-platform", /matches this operating system/],
    ["unexpected", /something unexpected/],
  ])("turns the %s reason into something the operator can act on", async (blocker, expected) => {
    vi.mocked(checkForUpdate).mockResolvedValue({ ...current, blocked_by: blocker });
    render(<UpdatesPanel Switch={Switch} />);
    expect(await screen.findByText(expected)).toBeVisible();
  });

  it("has a message for every reason the backend can return", () => {
    const blockers: UpdateBlocker[] = [
      "no-token", "token-rejected", "no-access", "offline",
      "no-release", "no-manifest", "unsupported-platform", "unexpected",
    ];
    for (const blocker of blockers) {
      // A sentence the operator can act on, never the wire name echoed back.
      const message = blockerMessage(blocker);
      expect(message.length).toBeGreaterThan(20);
      expect(message).not.toBe(blocker);
      expect(message).toMatch(/^[A-Z].* .*[.]$/);
    }
  });

  it("surfaces a failed install without leaving the button stuck", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(available);
    vi.mocked(installUpdate).mockRejectedValue(new Error("The update could not be installed: signature mismatch"));
    render(<UpdatesPanel Switch={Switch} />);
    fireEvent.click(await screen.findByRole("button", { name: /Install 0\.1\.3/ }));
    expect(await screen.findByRole("alert")).toHaveTextContent("signature mismatch");
    await waitFor(() => expect(screen.getByRole("button", { name: /Install 0\.1\.3/ })).not.toBeDisabled());
  });

  it("does not install when there is nothing available", async () => {
    vi.mocked(checkForUpdate).mockResolvedValue(current);
    render(<UpdatesPanel Switch={Switch} />);
    await screen.findByText("Up to date");
    await install();
    expect(installUpdate).not.toHaveBeenCalled();
  });
});
