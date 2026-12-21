import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { PEERING_EVENT, getPeeringDigest } from "../../lib/commands";
import type { PeeringDigest } from "../../types";
import { Card, Eyebrow } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { alertTone, peerRow, peeringLabel, showPeersCard, sortedAlerts } from "./peers";

const TONE_CLASS = { good: "lt-pill--done", warn: "lt-pill--warn", crit: "lt-pill--crit", neutral: "lt-pill--neutral" } as const;

/**
 * The other computers on this project (1.4.0): what each agent does, what it
 * plans, and the alerts for this checkout. Peer text is a report from a
 * different computer, so the card shows it as quoted text.
 */
export function PeersCard({ onSettings }: { onSettings: () => void }) {
  const [digest, setDigest] = useState<PeeringDigest | null>(null);

  const load = useCallback(() => {
    getPeeringDigest()
      .then(setDigest)
      .catch(() => setDigest(null));
  }, []);

  useEffect(() => {
    load();
    const subscriptions = [PEERING_EVENT, "file-changed"].map((event) => listen(event, load).catch(() => () => {}));
    // The age of each peer changes with time, also with no event.
    const timer = window.setInterval(load, 10_000);
    return () => {
      window.clearInterval(timer);
      subscriptions.forEach((subscription) => void subscription.then((stop) => stop()));
    };
  }, [load]);

  if (!showPeersCard(digest) || !digest) return null;
  const peers = (digest.peers ?? []).map(peerRow);
  const alerts = sortedAlerts(digest.alerts ?? []);
  const claims = digest.claims ?? [];

  return (
    <Card className="lt-peers" accent={alerts.some((alert) => alertTone(alert) === "crit")}>
      <div className="lt-peers-head">
        <Eyebrow>Peers</Eyebrow>
        <span className={`lt-pill ${digest.mode === "peered" ? "lt-pill--active" : "lt-pill--neutral"}`}>{peeringLabel(digest)}</span>
        {digest.origin && (
          <span className="lt-dim lt-peers-origin" title={`${digest.origin.upstream} at ${digest.origin.commit.slice(0, 9)}`}>
            {digest.origin.behind > 0 ? `${digest.origin.behind} behind ${digest.origin.upstream}` : `up to date with ${digest.origin.upstream}`}
            {digest.origin.fetch_error ? " · fetch failed" : ""}
          </span>
        )}
        <button type="button" className="lt-btn lt-btn--ghost lt-peers-settings" onClick={onSettings} aria-label="Open the peering settings">
          <Icon name="settings" size={13} />
        </button>
      </div>

      {alerts.length > 0 && (
        <ul className="lt-peers-alerts" aria-label="Alerts for this checkout">
          {alerts.map((alert) => (
            <li key={alert.id}>
              <span className={`lt-pill ${TONE_CLASS[alertTone(alert)]}`}>{alert.kind}</span>
              <span>{alert.text}</span>
              {(alert.paths ?? []).length > 0 && <span className="lt-mono lt-dim">{(alert.paths ?? []).join(", ")}</span>}
            </li>
          ))}
        </ul>
      )}

      {peers.length > 0 && (
        <div className="lt-peers-list">
          {peers.map((peer) => (
            <section key={peer.machine} className="lt-peers-peer" aria-label={`Peer ${peer.machine}`}>
              <header>
                <span className={`lt-peers-dot is-${peer.tone}`} aria-hidden="true" />
                <b>{peer.machine}</b>
                <span className="lt-dim">{peer.online ? `seen ${peer.age} ago` : `no answer for ${peer.age}`}</span>
              </header>
              <dl className="lt-kv">
                <dt>Works on</dt>
                <dd className="lt-mono">{peer.working.length ? peer.working.join(" · ") : "no claim"}</dd>
                <dt>Next</dt>
                <dd className="lt-mono">{peer.plan.length ? peer.plan.join(" · ") : "no plan"}</dd>
                <dt>State</dt>
                <dd>{peer.facts.join(" · ")}</dd>
              </dl>
              {peer.notices.map((notice) => (
                <blockquote key={notice.id} className="lt-peers-notice">
                  <span className="lt-pill lt-pill--neutral">{notice.kind}</span> {notice.text}
                </blockquote>
              ))}
              {peer.note && <blockquote className="lt-peers-note">{peer.note}</blockquote>}
            </section>
          ))}
        </div>
      )}

      {digest.mode === "alone" && <p className="lt-dim">Peering is on. No paired computer has this project open now.</p>}

      {claims.length > 0 && (
        <p className="lt-dim lt-peers-mine">
          Your claims: <span className="lt-mono">{claims.map((claim) => claim.target).join(", ")}</span>
        </p>
      )}
    </Card>
  );
}
