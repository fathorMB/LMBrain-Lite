import type { Alert, Claim, PeerSummary, PeeringDigest } from "../../types";

/** The tone of a line of the Peers card. */
export type PeerTone = "good" | "warn" | "crit" | "neutral";

export interface PeerRow {
  machine: string;
  online: boolean;
  age: string;
  /** What the peer works on now: its `working` claims. */
  working: string[];
  /** Its plan: its `next` claims. */
  plan: string[];
  /** Short facts: commits behind, sessions, main health. */
  facts: string[];
  tone: PeerTone;
  note: string | null;
  notices: Array<{ id: string; kind: string; text: string }>;
}

/** Seconds as a short age: `4 s`, `3 min`, `2 h`. */
export function shortAge(seconds: number): string {
  if (seconds < 60) return `${seconds} s`;
  if (seconds < 3600) return `${Math.round(seconds / 60)} min`;
  return `${Math.round(seconds / 3600)} h`;
}

function claimLabel(claim: Claim): string {
  const paths = claim.paths ?? [];
  return paths.length ? `${claim.target} (${paths.join(", ")})` : claim.target;
}

export function peerRow(peer: PeerSummary): PeerRow {
  const broken = peer.main_health.state === "broken";
  const facts: string[] = [];
  if (peer.behind > 0) facts.push(`${peer.behind} behind origin`);
  if (peer.ahead > 0) facts.push(`${peer.ahead} not pushed`);
  facts.push(peer.sessions === 1 ? "1 agent session" : `${peer.sessions} agent sessions`);
  if (broken) facts.push(`main broken${peer.main_health.commit ? ` at ${peer.main_health.commit.slice(0, 7)}` : ""}`);
  return {
    machine: peer.machine,
    online: !peer.stale,
    age: shortAge(peer.age_secs),
    working: peer.working.map(claimLabel),
    plan: peer.plan.map(claimLabel),
    facts,
    tone: broken ? "crit" : peer.stale ? "warn" : "good",
    note: peer.note ?? null,
    notices: peer.notices.map((notice) => ({ id: notice.id, kind: notice.kind, text: notice.text })),
  };
}

/** The label of the peering chip. */
export function peeringLabel(digest: PeeringDigest): string {
  const peers = digest.peers ?? [];
  switch (digest.mode) {
    case "off":
      return "Peering off";
    case "alone":
      return "No peer connected";
    case "peered":
      return peers.length === 1 ? "1 peer" : `${peers.length} peers`;
  }
}

/** Alerts first by weight: a broken main and claim conflicts before the rest. */
const WEIGHT: Record<Alert["kind"], number> = {
  "main-broken": 0,
  "claim-conflict": 1,
  "dependency-ready": 2,
  "behind-origin": 3,
  "peer-dirty-overlap": 4,
  "dependency-done-local": 5,
  "heads-up": 6,
  "main-fixed": 7,
};

export function sortedAlerts(alerts: Alert[]): Alert[] {
  return [...alerts].sort((a, b) => WEIGHT[a.kind] - WEIGHT[b.kind] || a.id.localeCompare(b.id));
}

export function alertTone(alert: Alert): PeerTone {
  if (alert.kind === "main-broken" || alert.kind === "claim-conflict") return "crit";
  if (alert.kind === "main-fixed") return "good";
  return "warn";
}

/** The card shows when peering is on, or when an alert or a view of origin exists. */
export function showPeersCard(digest: PeeringDigest | null | undefined): boolean {
  if (!digest) return false;
  return digest.mode !== "off" || (digest.alerts ?? []).length > 0;
}
