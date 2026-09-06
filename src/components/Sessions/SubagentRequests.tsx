import { useEffect, useMemo, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getSubagentSettings, subagentClose, subagentDecline, subagentDispatch } from "../../lib/commands";
import { agentBranch, modelForTier, REWORK_ROUTE_LABEL, reworkRoute, SUBAGENT_MODELS } from "../../lib/subagents";
import type { AgentHost, ClaudeModel, DispatchTarget, ReworkRoute, SessionInfo, SubagentRequest, SubagentSettings } from "../../types";
import { Card, Eyebrow, Pill } from "../Shared/Card";

function errorMessage(error: unknown, fallback: string) {
  if (typeof error === "string" && error.trim()) return error;
  if (error instanceof Error && error.message) return error.message;
  return fallback;
}

/**
 * The lead's sub-agent requests, in the Sessions side column. The operator
 * is the gate: nothing here opens a session until Dispatch is clicked, and a
 * confirmed dispatch above the cap waits, visibly, for a slot.
 */
export function SubagentRequests() {
  const { state, refreshSessions, refreshSubagents, setActiveSession, showToast } = useWorkspace();
  const [settings, setSettings] = useState<SubagentSettings | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [errors, setErrors] = useState<Record<string, string>>({});

  useEffect(() => {
    let cancelled = false;
    getSubagentSettings()
      .then((value) => {
        if (!cancelled) setSettings(value);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [state.subagentRequests]);

  const requests = useMemo(() => state.subagentRequests.filter((request) => !request.malformed), [state.subagentRequests]);
  const pending = requests.filter((request) => request.state === "pending");
  const dispatched = requests.filter((request) => request.state === "dispatched");
  const settled = requests.filter((request) => request.state === "declined" || request.state === "closed");
  const running = state.sessions.filter((session) => session.subagent_request && session.status === "running").length;
  const max = settings?.max_concurrent ?? null;
  const full = max !== null && running >= max;

  if (requests.length === 0) return null;

  const run = async (id: string, action: () => Promise<string | null>) => {
    setBusy(id);
    setErrors((current) => ({ ...current, [id]: "" }));
    try {
      const notice = await action();
      if (notice) showToast(notice);
      await Promise.all([refreshSubagents(), refreshSessions()]);
    } catch (error) {
      setErrors((current) => ({ ...current, [id]: errorMessage(error, "The request could not be updated.") }));
    } finally {
      setBusy(null);
    }
  };

  return (
    <Card flat className="lt-subagents" role="region" aria-label="Sub-agent requests">
      <Eyebrow>
        Sub-agent requests · {pending.length} pending
        {max !== null && (
          <span className="lt-dim" style={{ marginLeft: 8 }}>
            {running}/{max} slots
          </span>
        )}
      </Eyebrow>
      {pending.map((request) => (
        <PendingRequest
          key={request.id}
          request={request}
          full={full}
          max={max}
          busy={busy === request.id}
          error={errors[request.id]}
          route={request.rework_of ? reworkRouteFor(request.rework_of, requests, state.sessions) : null}
          onDispatch={(target, worktree) =>
            run(request.id, async () => {
              const outcome = await subagentDispatch(request.id, target, worktree);
              if (outcome.session_id) setActiveSession(outcome.session_id);
              return outcome.queued
                ? outcome.detail
                : `Dispatched ${request.id} as sub:${request.name} on ${targetLabel(target)}.`;
            })
          }
          onDecline={(reason) =>
            run(request.id, async () => {
              await subagentDecline(request.id, reason);
              return `Declined ${request.id}; the reason is written back for the lead.`;
            })
          }
          onWithdraw={() =>
            run(request.id, async () => {
              await subagentClose(request.id);
              return null;
            })
          }
        />
      ))}
      {dispatched.map((request) => {
        const session = state.sessions.find((candidate) => candidate.id === request.session_id);
        return (
          <div className="lt-subagent lt-subagent--dispatched" key={request.id}>
            <div className="lt-subagent-head">
              <span className="lt-mono lt-dim">{request.id}</span>
              <Pill kind="active">dispatched</Pill>
              {request.awaiting_review && <Pill kind="proposed">awaiting review</Pill>}
              <span className="lt-subagent-title">{request.title}</span>
            </div>
            <div className="lt-subagent-meta lt-mono">
              sub:{request.name} · {request.host ?? "claude"} · {request.model ?? "default"}
              {request.worktree ? ` · wt:${request.worktree}` : ""}
              {session ? ` · ${session.status}` : " · session gone"}
            </div>
            {request.rework_of && (
              <div className={`lt-subagent-route${request.context_reused === false ? " lt-subagent-route--fresh" : ""}`}>
                Rework of {request.rework_of} · {request.route ? REWORK_ROUTE_LABEL[request.route] : "route unknown"}
              </div>
            )}
            {errors[request.id] && (
              <div className="lt-critbox" role="alert">
                {errors[request.id]}
              </div>
            )}
            <div className="lt-subagent-actions">
              {session && (
                <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setActiveSession(session.id)}>
                  Open session
                </button>
              )}
              <button
                type="button"
                className="lt-btn lt-btn--ghost lt-btn--danger"
                disabled={busy === request.id}
                aria-label={`Close ${request.id}`}
                onClick={() =>
                  void run(request.id, async () => {
                    await subagentClose(request.id);
                    return `Closed ${request.id}.`;
                  })
                }
              >
                Close
              </button>
            </div>
          </div>
        );
      })}
      {settled.length > 0 && (
        <details className="lt-subagent-settled">
          <summary className="lt-dim">
            {settled.length} settled
          </summary>
          {settled.map((request) => (
            <div className="lt-subagent-settled-row" key={request.id}>
              <span className="lt-mono lt-dim">{request.id}</span>
              <Pill kind={request.state === "declined" ? "warn" : "neutral"}>{request.state}</Pill>
              <span className="lt-subagent-title">{request.title}</span>
              {(request.declined_reason ?? request.closed_reason) && (
                <span className="lt-dim lt-subagent-reason">{request.declined_reason ?? request.closed_reason}</span>
              )}
            </div>
          ))}
        </details>
      )}
    </Card>
  );
}

/** What a dispatch will actually run, in the words the operator reads (#20). */
function targetLabel(target: DispatchTarget) {
  return target.host === "diorama" ? "Diorama · its configured engine" : `Claude Code · ${target.model}`;
}

function reworkRouteFor(originalId: string, requests: SubagentRequest[], sessions: SessionInfo[]) {
  const original = requests.find((candidate) => candidate.id === originalId);
  return original ? reworkRoute(original, sessions) : null;
}

function PendingRequest({
  request,
  full,
  max,
  busy,
  error,
  route,
  onDispatch,
  onDecline,
  onWithdraw,
}: {
  request: SubagentRequest;
  full: boolean;
  max: number | null;
  busy: boolean;
  error?: string;
  /** For a rework: where the dispatch will go, decided before confirming. */
  route: ReworkRoute | null;
  onDispatch: (target: DispatchTarget, worktree: boolean) => Promise<void>;
  onDecline: (reason: string) => Promise<void>;
  onWithdraw: () => Promise<void>;
}) {
  const [host, setHost] = useState<AgentHost>("claude");
  const [model, setModel] = useState<ClaudeModel>(modelForTier(request.tier));
  const [worktree, setWorktree] = useState(false);
  const inheritedWorktree = request.worktree;
  const [declining, setDeclining] = useState(false);
  const [reason, setReason] = useState("");

  const target: DispatchTarget = host === "diorama" ? { host: "diorama" } : { host: "claude", model };
  // Diorama's one-level dispatch rule travels in the worktree's `.mcp.json`,
  // so a Diorama sub-agent must have a worktree: forced on for a fresh
  // request, and impossible for a rework whose original ran in the main tree
  // — which is refused here rather than at the end of a dispatch (#20).
  const needsWorktree = host === "diorama";
  const effectiveWorktree = needsWorktree || worktree;
  const worktreeMissing = needsWorktree && !inheritedWorktree && !!request.rework_of;

  return (
    <div className="lt-subagent" data-request={request.id}>
      <div className="lt-subagent-head">
        <span className="lt-mono lt-dim">{request.id}</span>
        <Pill kind="proposed">{request.queued ? "queued" : "pending"}</Pill>
        <span className="lt-subagent-title">{request.title}</span>
      </div>
      <div className="lt-subagent-meta lt-mono">
        {request.task} · {request.tier} · sub:{request.name}
      </div>
      {request.rework_of && (
        <div className={`lt-subagent-route${route === "fresh" ? " lt-subagent-route--fresh" : ""}`}>
          Rework of {request.rework_of} · {route ? REWORK_ROUTE_LABEL[route] : "original request not found"}
          {route === "fresh" && ": the sub-agent will be told the original brief, your feedback and what the previous attempt logged."}
        </div>
      )}
      <details className="lt-subagent-brief">
        <summary>Brief</summary>
        <pre className="lt-subagent-pre">{request.brief}</pre>
        {request.files.length > 0 && (
          <>
            <div className="lt-dim" style={{ fontSize: 11.5, marginTop: 6 }}>May touch</div>
            <ul className="lt-subagent-files lt-mono">
              {request.files.map((file) => (
                <li key={file}>{file}</li>
              ))}
            </ul>
          </>
        )}
        <div className="lt-dim" style={{ fontSize: 11.5, marginTop: 6 }}>Done when</div>
        <pre className="lt-subagent-pre">{request.done_when}</pre>
      </details>
      {request.queued ? (
        <div className="lt-subagent-queued">
          Queued on {request.model ?? model}
          {request.worktree_requested ? ", in a dedicated worktree" : ""}: every slot is taken{max !== null ? ` (cap ${max})` : ""}. It opens on its own when one frees.
        </div>
      ) : (
        <>
          <label className="lt-subagent-model">
            <span className="lt-dim">Host</span>
            <select
              className="app-select lt-input"
              aria-label={`Host for ${request.id}`}
              value={host}
              onChange={(event) => setHost(event.target.value as AgentHost)}
            >
              <option value="claude">Claude Code</option>
              <option value="diorama">Diorama</option>
            </select>
          </label>
          {host === "claude" ? (
            <label className="lt-subagent-model">
              <span className="lt-dim">Model</span>
              <select
                className="app-select lt-input"
                aria-label={`Model for ${request.id}`}
                value={model}
                onChange={(event) => setModel(event.target.value as ClaudeModel)}
              >
                {SUBAGENT_MODELS.map((candidate) => (
                  <option key={candidate} value={candidate}>
                    {candidate}
                    {candidate === modelForTier(request.tier) ? ` · ${request.tier} default` : ""}
                  </option>
                ))}
              </select>
            </label>
          ) : (
            <div className="lt-subagent-meta">
              The <span className="lt-mono">{request.tier}</span> tier stays informational on Diorama: the engine is whatever your Diorama configuration points at, and this app does not choose it.
            </div>
          )}
          {inheritedWorktree ? (
            <div className="lt-subagent-meta">Runs in worktree <span className="lt-mono">{inheritedWorktree}</span>, where the original work is.</div>
          ) : (
            !request.rework_of && (
              <label className="lt-subagent-worktree">
                <input
                  type="checkbox"
                  checked={effectiveWorktree}
                  disabled={needsWorktree}
                  onChange={(event) => setWorktree(event.target.checked)}
                  aria-label={`Dedicated worktree for ${request.id}`}
                />
                <span>
                  In a dedicated worktree on branch <span className="lt-mono">{agentBranch(request.task, request.name)}</span>
                  {needsWorktree ? " — required on Diorama, where the one-level dispatch rule travels in that worktree's .mcp.json" : ""}
                </span>
              </label>
            )
          )}
          {worktreeMissing && (
            <div className="lt-critbox" role="alert">
              {request.rework_of} ran in the main tree, so this rework cannot go to Diorama: the rule that stops a sub-agent dispatching further sub-agents has nowhere to live. Send it to Claude Code.
            </div>
          )}
          <div className="lt-subagent-meta">Dispatches on {targetLabel(target)}.</div>
          {full && (
            <div className="lt-subagent-queued">
              Every sub-agent slot is in use{max !== null ? ` (cap ${max})` : ""}. Dispatch queues it until one frees.
            </div>
          )}
        </>
      )}
      {error && (
        <div className="lt-critbox" role="alert">
          {error}
        </div>
      )}
      {declining ? (
        <div className="lt-subagent-decline">
          <input
            className="lt-input"
            aria-label={`Reason for declining ${request.id}`}
            placeholder="Why, for the lead to read"
            value={reason}
            onChange={(event) => setReason(event.target.value)}
          />
          <button type="button" className="lt-btn lt-btn--danger" disabled={busy || !reason.trim()} onClick={() => void onDecline(reason.trim())}>
            Confirm decline
          </button>
          <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setDeclining(false)}>
            Back
          </button>
        </div>
      ) : (
        <div className="lt-subagent-actions">
          {request.queued ? (
            <button type="button" className="lt-btn lt-btn--ghost" disabled={busy} aria-label={`Withdraw ${request.id}`} onClick={() => void onWithdraw()}>
              Withdraw
            </button>
          ) : (
            <>
              <button type="button" className="lt-btn lt-btn--primary" disabled={busy || worktreeMissing} aria-label={`Dispatch ${request.id}`} onClick={() => void onDispatch(target, effectiveWorktree)}>
                {busy ? "Working…" : full && route !== "live" ? "Dispatch (queue)" : "Dispatch"}
              </button>
              <button type="button" className="lt-btn lt-btn--ghost" disabled={busy} aria-label={`Decline ${request.id}`} onClick={() => setDeclining(true)}>
                Decline
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
}
