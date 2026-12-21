// Sample peering data for the browser mock (1.4.0).
// `?mock&peers=none` shows no peer, `?mock&peers=stale` a peer that does not
// answer, `?mock&peers=two` two peers. The default is one peer.
import type { PeerSummary, PeeringDigest, PeeringStatus } from "../types";

const now = () => Math.floor(Date.now() / 1000);

function scenario(): "none" | "one" | "two" | "stale" | "off" {
  const value = new URLSearchParams(window.location.search).get("peers");
  return value === "none" || value === "two" || value === "stale" || value === "off" ? value : "one";
}

function laptop(stale: boolean): PeerSummary {
  return {
    machine: "laptop",
    stale,
    age_secs: stale ? 95 : 4,
    branch: "main",
    head: "9c1e2f47a0d3b5c6e7f8091a2b3c4d5e6f708192",
    behind: 0,
    ahead: 1,
    sessions: 1,
    active: [
      {
        id: "M-03",
        title: "Admin dashboard",
        tasks: [
          { id: "T-02", title: "Users list + search", state: "open" },
          { id: "T-04", title: "Audit log view", state: "blocked", waits_for: ["M-02/T-07"] },
        ],
      },
    ],
    working: [
      { target: "M-03/T-02", kind: "working", paths: ["src/admin/users/**"], by: "lead@laptop", pid: 4812, since: now() - 1500 },
    ],
    plan: [{ target: "M-03/T-03", kind: "next", by: "lead@laptop", pid: 4812, since: now() - 1400 }],
    notices: [
      {
        id: "N-1",
        kind: "heads-up",
        text: "Renamed the Session type to AuthSession. Update the imports.",
        paths: ["src/auth/session.ts"],
        commit: "9c1e2f4",
        by: "lead@laptop",
        at: now() - 900,
      },
    ],
    main_health: { state: "ok", commit: "4a2d91c", reason: "The build passes again." },
    note: "I work on the admin users list. Do not change src/admin/users/.",
  };
}

function desktop(): PeerSummary {
  return {
    machine: "desktop",
    stale: false,
    age_secs: 7,
    branch: "main",
    head: "4a2d91c0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e6",
    behind: 2,
    ahead: 0,
    sessions: 0,
    active: [],
    working: [],
    plan: [],
    notices: [
      {
        id: "N-2",
        kind: "main-broken",
        text: "main does not compile at 4a2d91c. I repair the migration now.",
        commit: "4a2d91c",
        by: "lead@desktop",
        at: now() - 300,
      },
    ],
    main_health: { state: "broken", commit: "4a2d91c", reason: "main does not compile at 4a2d91c. I repair the migration now." },
  };
}

export function peeringDigestFixture(): PeeringDigest {
  const kind = scenario();
  const origin = { upstream: "origin/main", commit: "9c1e2f47a0d3b5c6e7f8091a2b3c4d5e6f708192", ahead: 0, behind: 1, computed: now() - 20 };
  if (kind === "off") return { mode: "off", origin };
  if (kind === "none") return { mode: "alone", origin };
  const peers = kind === "two" ? [laptop(false), desktop()] : [laptop(kind === "stale")];
  return {
    mode: "peered",
    peers,
    claims: [{ target: "M-02/T-07", kind: "working", paths: ["src/auth/logout.ts"], by: "lead@studio", pid: 1720, since: now() - 600 }],
    alerts: [
      {
        id: "dependency-done-local:laptop:M-02/T-06:M-03/T-01",
        kind: "dependency-done-local",
        text: "laptop set M-03/T-01 to done, but the commit is not on origin yet. Your task M-02/T-06 waits for it.",
        machine: "laptop",
        task: "M-02/T-06",
      },
      ...(kind === "two"
        ? [{ id: "notice:desktop:N-2", kind: "main-broken" as const, text: "desktop (main-broken): main does not compile at 4a2d91c.", machine: "desktop", commit: "4a2d91c" }]
        : []),
    ],
    origin,
  };
}

export function peeringStatusFixture(): PeeringStatus {
  const kind = scenario();
  const enabled = kind !== "off";
  const paired = kind === "none" ? [] : [{ machine: "laptop", paired_at: now() - 86_400 }, ...(kind === "two" ? [{ machine: "desktop", paired_at: now() - 3_600 }] : [])];
  return {
    settings: { enabled, machine_name: "studio", port: 47821, fetch_enabled: true, fetch_interval_secs: 120, paired },
    mode: peeringDigestFixture().mode,
    reason: enabled ? undefined : "Peering is off in Settings.",
    project_identity: "github.com/owner/atlas-api",
    listening: enabled,
    instances: enabled
      ? [
          { machine: "laptop", address: "192.168.1.24", port: 47821, app: "1.4.0", same_project: true, paired: kind !== "none", last_snapshot: kind === "stale" ? now() - 95 : now() - 4 },
          { machine: "desktop", address: "192.168.1.31", port: 47821, app: "1.4.0", same_project: true, paired: kind === "two", last_snapshot: kind === "two" ? now() - 7 : undefined },
          { machine: "media-pc", address: "192.168.1.40", port: 47821, app: "1.3.1", same_project: false, paired: false },
        ]
      : [],
    origin: { upstream: "origin/main", commit: "9c1e2f47a0d3b5c6e7f8091a2b3c4d5e6f708192", ahead: 0, behind: 1, computed: now() - 20 },
  };
}
