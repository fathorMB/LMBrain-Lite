import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import {
  PEERING_EVENT,
  acceptPeerRequest,
  cancelPeerPairing,
  confirmPeerPairing,
  declinePeerRequest,
  getPeeringStatus,
  refreshOriginNow,
  removePeerPairing,
  startPeerPairing,
  updatePeeringSettings,
} from "../../lib/commands";
import type { LanInstance, PeeringSettingsPatch, PeeringStatus } from "../../types";
import { Icon } from "../Shared/Icon";
import { SettingRow, SettingsSection, Switch } from "./SettingsParts";
import { useSaved } from "./useSaved";

function message(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

/** Settings → Peering (1.4.0): the view of origin, LAN peering, and the pairings. */
export function PeeringPanel() {
  const [status, setStatus] = useState<PeeringStatus | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, flash] = useSaved();

  const load = useCallback(() => {
    getPeeringStatus()
      .then(setStatus)
      .catch((reason: unknown) => setError(message(reason)));
  }, []);

  useEffect(() => {
    load();
    const subscription = listen(PEERING_EVENT, load).catch(() => () => {});
    return () => void subscription.then((stop) => stop());
  }, [load]);

  const run = async (action: () => Promise<PeeringStatus>, confirm = true) => {
    setError(null);
    try {
      setStatus(await action());
      if (confirm) flash();
    } catch (reason) {
      setError(message(reason));
      load();
    }
  };
  const change = (patch: PeeringSettingsPatch) => run(() => updatePeeringSettings(patch));

  if (!status) {
    return (
      <div className="lt-set-cards">
        {error ? <p role="alert" className="lt-set-error">{error}</p> : <p className="lt-dim">Loading the peering settings…</p>}
      </div>
    );
  }
  const { settings } = status;

  return (
    <div className="lt-set-cards lt-stagger">
      <SettingsSection icon="branch" id="origin" title="View of origin" purpose="Which tasks are done on GitHub, and how far this checkout is behind. It needs no other computer.">
        <SettingRow
          title="Fetch origin"
          hint={
            <>
              The app runs <code>git fetch</code> at each interval. A fetch changes only the remote refs: never your files or your branch.
            </>
          }
          saved={saved}
          control={<Switch checked={settings.fetch_enabled} onChange={(next) => void change({ fetch_enabled: next })} label="Fetch origin" />}
        />
        <SettingRow
          title="Interval"
          hint="Seconds between two fetches. The lowest value is 30."
          control={
            <input
              className="lt-input lt-set-number"
              type="number"
              min={30}
              step={30}
              aria-label="Fetch interval in seconds"
              defaultValue={settings.fetch_interval_secs}
              key={settings.fetch_interval_secs}
              onBlur={(event) => {
                const value = Number(event.currentTarget.value);
                if (Number.isFinite(value) && value !== settings.fetch_interval_secs) void change({ fetch_interval_secs: value });
              }}
            />
          }
        />
        <div className="lt-set-row">
          <div className="lt-set-row-text">
            <div className="lt-set-row-title">
              {status.origin
                ? status.origin.behind > 0
                  ? `${status.origin.behind} commit(s) behind ${status.origin.upstream}`
                  : `Up to date with ${status.origin.upstream}`
                : "No view of origin yet"}
            </div>
            {status.origin?.fetch_error && <div className="lt-set-row-hint">The last fetch failed: {status.origin.fetch_error}</div>}
          </div>
          <div className="lt-set-row-control">
            <button type="button" className="lt-btn" onClick={() => void run(refreshOriginNow, false)}>
              <Icon name="refresh" size={13} /> Fetch now
            </button>
          </div>
        </div>
      </SettingsSection>

      <SettingsSection icon="link" id="peering" title="LAN peering" purpose="Computers in this LAN with the same project open tell their agents what the other agents do.">
        <SettingRow
          title="Peering"
          hint="Off by default. The first start can show the Windows firewall prompt: allow the app on private networks only."
          control={<Switch checked={settings.enabled} onChange={(next) => void change({ enabled: next })} label="Enable LAN peering" />}
        />
        <SettingRow
          title="Machine name"
          hint={
            <>
              The name of this computer on the LAN and in the log, for example <code>lead@{settings.machine_name}</code>. The other computers know this computer by its name: after a change, remove the pairings and pair again.
            </>
          }
          control={
            <input
              className="lt-input"
              aria-label="Machine name"
              defaultValue={settings.machine_name}
              key={settings.machine_name}
              maxLength={32}
              onBlur={(event) => {
                const value = event.currentTarget.value.trim();
                if (value && value !== settings.machine_name) void change({ machine_name: value });
              }}
            />
          }
        />
        <SettingRow
          title="Port"
          hint="The TCP port of the app on the LAN. Use the same port on each computer."
          control={
            <input
              className="lt-input lt-set-number"
              type="number"
              min={1024}
              max={65535}
              aria-label="Peering port"
              defaultValue={settings.port}
              key={settings.port}
              onBlur={(event) => {
                const value = Number(event.currentTarget.value);
                if (Number.isInteger(value) && value !== settings.port) void change({ port: value });
              }}
            />
          }
        />
        <p className="lt-dim lt-set-note">
          {status.reason ??
            (status.mode === "peered" ? "A paired computer has this project open." : status.listening ? "The app listens and looks for other computers." : "The app does not listen.")}
          {status.project_identity && (
            <>
              {" "}
              Project: <code>{status.project_identity}</code>. On the network, the app sends only a hash of it.
            </>
          )}
        </p>
        {status.error && (
          <p role="alert" className="lt-set-error">
            {status.error}
          </p>
        )}
      </SettingsSection>

      {settings.enabled && <PairingSection status={status} run={run} />}

      {error && (
        <p role="alert" className="lt-set-error">
          {error}
        </p>
      )}
    </div>
  );
}

function PairingSection({ status, run }: { status: PeeringStatus; run: (action: () => Promise<PeeringStatus>, confirm?: boolean) => Promise<void> }) {
  const [pin, setPin] = useState("");
  const pairedOffline = status.settings.paired.filter((peer) => !status.instances.some((instance) => instance.machine === peer.machine));

  return (
    <SettingsSection icon="environment" id="computers" title="Computers in the LAN" purpose="Pair a computer one time. Then the two apps exchange data when they have the same project open.">
      {status.pin_request && (
        <div className="lt-set-pin" role="status">
          <Icon name="key" size={16} />
          {status.pin_request.accepted ? (
            <div>
              Type this PIN on <b>{status.pin_request.machine}</b>:
              <div className="lt-set-pin-code lt-mono">{status.pin_request.pin}</div>
              <span className="lt-dim">The PIN expires in {status.pin_request.expires_in_secs} s.</span>
            </div>
          ) : (
            <div>
              <b>{status.pin_request.machine}</b> asks to pair. Accept only if you started the pairing on that computer, and if it shows the same verification code:
              <div className="lt-set-check lt-mono" aria-label="Verification code">
                {status.pin_request.check}
              </div>
              <div className="lt-set-pin-row">
                <button type="button" className="lt-btn lt-btn--primary" onClick={() => void run(acceptPeerRequest, false)}>
                  Accept and show the PIN
                </button>
                <button type="button" className="lt-btn lt-btn--ghost" onClick={() => void run(declinePeerRequest, false)}>
                  Decline
                </button>
              </div>
            </div>
          )}
        </div>
      )}
      {status.pairing && (
        <form
          className="lt-set-pin"
          onSubmit={(event) => {
            event.preventDefault();
            void run(() => confirmPeerPairing(pin)).then(() => setPin(""));
          }}
        >
          <Icon name="key" size={16} />
          <div>
            On <b>{status.pairing.machine}</b>, check that the verification code is <b className="lt-mono">{status.pairing.check}</b>. Accept the request there, then type the PIN that it shows.
            <div className="lt-set-pin-row">
              <input className="lt-input lt-mono" inputMode="numeric" maxLength={6} aria-label="PIN" value={pin} onChange={(event) => setPin(event.currentTarget.value.replace(/\D/g, ""))} />
              <button type="submit" className="lt-btn lt-btn--primary" disabled={pin.length !== 6}>
                Pair
              </button>
              <button type="button" className="lt-btn lt-btn--ghost" onClick={() => void run(cancelPeerPairing, false)}>
                Cancel
              </button>
            </div>
          </div>
        </form>
      )}
      {status.instances.length === 0 && pairedOffline.length === 0 ? (
        <p className="lt-dim">No other LMBrain Lite app is in the LAN now.</p>
      ) : (
        <ul className="lt-set-peers" aria-label="Computers in the LAN">
          {status.instances.map((instance) => (
            <InstanceRow key={instance.machine} instance={instance} busy={Boolean(status.pairing)} run={run} />
          ))}
          {pairedOffline.map((peer) => (
            <li key={peer.machine}>
              <b>{peer.machine}</b>
              <span className="lt-pill lt-pill--neutral">paired</span>
              <span className="lt-dim">not in the LAN now</span>
              <button type="button" className="lt-btn lt-btn--ghost" onClick={() => void run(() => removePeerPairing(peer.machine))}>
                Remove
              </button>
            </li>
          ))}
        </ul>
      )}
    </SettingsSection>
  );
}

function InstanceRow({ instance, busy, run }: { instance: LanInstance; busy: boolean; run: (action: () => Promise<PeeringStatus>, confirm?: boolean) => Promise<void> }) {
  return (
    <li>
      <b>{instance.machine}</b>
      <span className="lt-mono lt-dim">
        {instance.address}:{instance.port}
      </span>
      <span className={`lt-pill ${instance.same_project ? "lt-pill--active" : "lt-pill--neutral"}`}>{instance.same_project ? "same project" : "other project"}</span>
      {instance.paired && <span className="lt-pill lt-pill--done">paired</span>}
      {instance.error && <span className="lt-set-error">{instance.error}</span>}
      {instance.paired ? (
        <button type="button" className="lt-btn lt-btn--ghost" onClick={() => void run(() => removePeerPairing(instance.machine))}>
          Remove
        </button>
      ) : (
        <button type="button" className="lt-btn" disabled={busy} onClick={() => void run(() => startPeerPairing(instance.machine), false)}>
          Pair
        </button>
      )}
    </li>
  );
}
