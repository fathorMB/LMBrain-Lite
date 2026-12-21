import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { PeersCard } from "../components/Pulse/PeersCard";
import { alertTone, peerRow, peeringLabel, shortAge, showPeersCard, sortedAlerts } from "../components/Pulse/peers";
import { PeeringPanel } from "../components/Settings/SettingsPeering";
import { changeLabel } from "../components/Performance/model";
import { actorInitial } from "../components/Pulse/model";
import { actorKind, actorMachine, actorRole } from "../components/Viz/palette";
import * as commands from "../lib/commands";
import type { Alert, PeerSummary, PeeringDigest, PeeringStatus } from "../types";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../lib/commands", () => ({
  PEERING_EVENT: "peering-changed",
  getPeeringDigest: vi.fn(),
  getPeeringStatus: vi.fn(),
  updatePeeringSettings: vi.fn(),
  startPeerPairing: vi.fn(),
  confirmPeerPairing: vi.fn(),
  cancelPeerPairing: vi.fn(),
  acceptPeerRequest: vi.fn(),
  declinePeerRequest: vi.fn(),
  removePeerPairing: vi.fn(),
  refreshOriginNow: vi.fn(),
}));

const peer = (overrides: Partial<PeerSummary> = {}): PeerSummary => ({
  machine: "laptop",
  stale: false,
  age_secs: 4,
  head: "abc",
  behind: 0,
  ahead: 1,
  sessions: 1,
  active: [],
  working: [{ target: "M-03/T-02", kind: "working", paths: ["src/admin/**"], by: "lead@laptop", pid: 1, since: 1 }],
  plan: [{ target: "M-03/T-03", kind: "next", by: "lead@laptop", pid: 1, since: 1 }],
  notices: [],
  main_health: { state: "ok" },
  note: "Do not change src/admin/.",
  ...overrides,
});

const alert = (kind: Alert["kind"], id = kind): Alert => ({ id, kind, text: `${kind} text` });

describe("peers model", () => {
  it("describes a peer, its claims and its state", () => {
    const row = peerRow(peer());
    expect(row.working).toEqual(["M-03/T-02 (src/admin/**)"]);
    expect(row.plan).toEqual(["M-03/T-03"]);
    expect(row.facts).toContain("1 not pushed");
    expect(row.tone).toBe("good");
    expect(peerRow(peer({ stale: true })).tone).toBe("warn");
    expect(peerRow(peer({ main_health: { state: "broken", commit: "4a2d91c00" } })).facts).toContain("main broken at 4a2d91c");
    expect(shortAge(4)).toBe("4 s");
    expect(shortAge(180)).toBe("3 min");
  });

  it("labels the mode and sorts the alerts by weight", () => {
    expect(peeringLabel({ mode: "off" })).toBe("Peering off");
    expect(peeringLabel({ mode: "peered", peers: [peer(), peer({ machine: "desktop" })] })).toBe("2 peers");
    const sorted = sortedAlerts([alert("heads-up"), alert("main-broken"), alert("dependency-ready")]);
    expect(sorted.map((item) => item.kind)).toEqual(["main-broken", "dependency-ready", "heads-up"]);
    expect(alertTone(alert("claim-conflict"))).toBe("crit");
    expect(alertTone(alert("main-fixed"))).toBe("good");
    expect(showPeersCard({ mode: "off" })).toBe(false);
    expect(showPeersCard({ mode: "off", alerts: [alert("dependency-ready")] })).toBe(true);
  });

  it("keeps the role of an actor with a machine part", () => {
    expect(actorRole("lead@studio")).toBe("lead");
    expect(actorMachine("sub:tests@laptop-2")).toBe("laptop-2");
    expect(actorMachine("operator")).toBeNull();
    expect(actorKind("sub:tests@laptop")).toBe("sub");
    expect(actorInitial("operator@studio")).toBe("O");
  });

  it("labels a change of text in the budget history", () => {
    const base = { key: "reference_machine", view: null, from: null, to: null, reason: "r", by: "lead", changed: "2026-12-21", milestone: null };
    expect(changeLabel({ ...base, from_text: "RTX 3060", to_text: "RTX 4070" })).toBe("RTX 3060 → RTX 4070");
    expect(changeLabel({ ...base, key: "memory_mb", from: 1024, to: null })).toContain("removed");
  });
});

describe("PeersCard", () => {
  beforeEach(() => vi.clearAllMocks());

  it("shows nothing when peering is off and nothing is open", async () => {
    vi.mocked(commands.getPeeringDigest).mockResolvedValue({ mode: "off" });
    const { container } = render(<PeersCard onSettings={() => {}} />);
    await waitFor(() => expect(commands.getPeeringDigest).toHaveBeenCalled());
    expect(container.textContent).toBe("");
  });

  it("shows the peers, the alerts and the local claims", async () => {
    const digest: PeeringDigest = {
      mode: "peered",
      peers: [peer()],
      claims: [{ target: "M-02/T-07", kind: "working", by: "lead@studio", pid: 2, since: 1 }],
      alerts: [alert("dependency-done-local", "a1"), alert("main-broken", "a2")],
      origin: { upstream: "origin/main", commit: "9c1e2f47", ahead: 0, behind: 2, computed: 1 },
    };
    vi.mocked(commands.getPeeringDigest).mockResolvedValue(digest);
    const onSettings = vi.fn();
    render(<PeersCard onSettings={onSettings} />);
    expect(await screen.findByText("1 peer")).toBeTruthy();
    expect(screen.getByText("2 behind origin/main")).toBeTruthy();
    expect(screen.getByLabelText("Peer laptop")).toBeTruthy();
    expect(screen.getByText("M-03/T-02 (src/admin/**)")).toBeTruthy();
    expect(screen.getByText("Do not change src/admin/.")).toBeTruthy();
    const alerts = screen.getByLabelText("Alerts for this checkout").querySelectorAll("li");
    expect(alerts[0]?.textContent).toContain("main-broken");
    expect(screen.getByText("M-02/T-07")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Open the peering settings"));
    expect(onSettings).toHaveBeenCalled();
  });
});

describe("Settings → Peering", () => {
  const status = (overrides: Partial<PeeringStatus> = {}): PeeringStatus => ({
    settings: { enabled: true, machine_name: "studio", port: 47821, fetch_enabled: true, fetch_interval_secs: 120, paired: [] },
    mode: "alone",
    listening: true,
    project_identity: "github.com/owner/game",
    instances: [{ machine: "laptop", address: "192.168.1.24", port: 47821, app: "1.4.0", same_project: true, paired: false }],
    ...overrides,
  });

  beforeEach(() => vi.clearAllMocks());

  it("changes a setting and pairs a computer with its PIN", async () => {
    vi.mocked(commands.getPeeringStatus).mockResolvedValue(status());
    vi.mocked(commands.updatePeeringSettings).mockResolvedValue(status({ settings: { ...status().settings, enabled: false } }));
    vi.mocked(commands.startPeerPairing).mockResolvedValue(status({ pairing: { machine: "laptop", check: "482 913" } }));
    vi.mocked(commands.confirmPeerPairing).mockResolvedValue(
      status({ settings: { ...status().settings, paired: [{ machine: "laptop", paired_at: 1 }] }, instances: [{ ...status().instances[0]!, paired: true }] }),
    );
    render(<PeeringPanel />);
    expect(await screen.findByText("same project")).toBeTruthy();
    expect(screen.getByText("github.com/owner/game")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Pair" }));
    const pin = await screen.findByLabelText("PIN");
    expect(screen.getByText("482 913")).toBeTruthy();
    fireEvent.change(pin, { target: { value: "12a3456" } });
    expect((pin as HTMLInputElement).value).toBe("123456");
    fireEvent.click(screen.getAllByRole("button", { name: "Pair" }).find((button) => button.getAttribute("type") === "submit")!);
    await waitFor(() => expect(commands.confirmPeerPairing).toHaveBeenCalledWith("123456"));
    expect(await screen.findByText("paired")).toBeTruthy();

    fireEvent.click(screen.getByRole("switch", { name: "Enable LAN peering" }));
    await waitFor(() => expect(commands.updatePeeringSettings).toHaveBeenCalledWith({ enabled: false }));
  });

  it("shows the PIN only after the operator accepts the request", async () => {
    vi.mocked(commands.getPeeringStatus).mockResolvedValue(status({ pin_request: { machine: "laptop", check: "120 345", accepted: false, expires_in_secs: 90 } }));
    vi.mocked(commands.acceptPeerRequest).mockResolvedValue(status({ pin_request: { machine: "laptop", check: "120 345", accepted: true, pin: "482913", expires_in_secs: 120 } }));
    render(<PeeringPanel />);
    expect(await screen.findByLabelText("Verification code")).toBeTruthy();
    expect(screen.queryByText("482913")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Accept and show the PIN" }));
    expect(await screen.findByText("482913")).toBeTruthy();
    expect(screen.getByText(/expires in 120 s/)).toBeTruthy();
  });

  it("shows an error of the pairing", async () => {
    vi.mocked(commands.getPeeringStatus).mockResolvedValue(status({ pairing: { machine: "laptop", check: "482 913" } }));
    vi.mocked(commands.confirmPeerPairing).mockRejectedValue(new Error("The PIN is not correct."));
    render(<PeeringPanel />);
    const pin = await screen.findByLabelText("PIN");
    fireEvent.change(pin, { target: { value: "000000" } });
    fireEvent.submit(pin.closest("form")!);
    expect(await screen.findByText("The PIN is not correct.")).toBeTruthy();
  });
});
