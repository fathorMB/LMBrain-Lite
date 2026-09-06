import { useEffect, useState } from "react";
import { getGitWorktrees, listOllamaModels } from "../../lib/commands";
import type { AgentHost, ClaudeModel, GitWorktree, ModelRoute, OllamaModel } from "../../types";
import { Eyebrow } from "../Shared/Card";

export interface NewSessionModalProps {
  isOpen: boolean;
  onClose: () => void;
  onSubmit: (params: { host: AgentHost; route: ModelRoute; model?: string; claude_model?: ClaudeModel; label?: string; worktree?: string }) => Promise<void>;
}

/** The closed set `--model` may receive; "default" leaves Claude Code's own choice. */
const CLAUDE_MODELS: Array<{ value: ClaudeModel | "default"; label: string; hint: string }> = [
  { value: "default", label: "Default", hint: "Whatever Claude Code is configured to use" },
  { value: "opus", label: "Opus", hint: "Most capable, most expensive" },
  { value: "sonnet", label: "Sonnet", hint: "Balanced" },
  { value: "haiku", label: "Haiku", hint: "Fastest and cheapest" },
];

function ModeButton({ label, selected, onClick }: { label: string; selected: boolean; onClick: () => void }) {
  return (
    <button type="button" className="lt-mode" onClick={onClick} aria-pressed={selected}>
      {label}
    </button>
  );
}

export function NewSessionModal({ isOpen, onClose, onSubmit }: NewSessionModalProps) {
  const [host, setHost] = useState<AgentHost>("claude");
  const [route, setRoute] = useState<ModelRoute>("native");
  const [model, setModel] = useState("");
  const [claudeModel, setClaudeModel] = useState<ClaudeModel | "default">("default");
  const [worktree, setWorktree] = useState("");
  const [worktrees, setWorktrees] = useState<GitWorktree[]>([]);

  // Linked worktrees a session may run in (#18): read from git's registry
  // each time the modal opens, so a worktree created a moment ago shows up.
  useEffect(() => {
    if (!isOpen) return;
    let cancelled = false;
    getGitWorktrees()
      .then((list) => {
        if (!cancelled) setWorktrees(list.filter((entry) => !entry.prunable));
      })
      .catch(() => {
        if (!cancelled) setWorktrees([]);
      });
    return () => {
      cancelled = true;
    };
  }, [isOpen]);
  const [label, setLabel] = useState("");
  const [models, setModels] = useState<OllamaModel[]>([]);
  const [modelsLoading, setModelsLoading] = useState(false);
  const [modelsError, setModelsError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [submitError, setSubmitError] = useState<string | null>(null);

  if (!isOpen) return null;

  const refreshModels = async () => {
    setModelsLoading(true);
    setModelsError(null);
    try {
      const nextModels = await listOllamaModels();
      setModels(nextModels);
      setModel((current) => (current && nextModels.some((entry) => entry.name === current) ? current : (nextModels[0]?.name ?? "")));
    } catch (error) {
      setModelsError(typeof error === "string" ? error : "Unable to list local Ollama models");
    } finally {
      setModelsLoading(false);
    }
  };

  const ensureModelsLoaded = () => {
    if (models.length === 0 && !modelsLoading) void refreshModels();
  };

  const handleStart = async () => {
    setSubmitting(true);
    setSubmitError(null);
    try {
      await onSubmit({
        host,
        route,
        model: route === "ollama" ? model : undefined,
        claude_model: route === "native" && claudeModel !== "default" ? claudeModel : undefined,
        label,
        worktree: worktree || undefined,
      });
      setLabel("");
    } catch (error) {
      setSubmitError(typeof error === "string" ? error : "Failed to start session");
    } finally {
      setSubmitting(false);
    }
  };

  const disabled = submitting || (route === "ollama" && !model);

  return (
    <div
      role="presentation"
      className="lt-modal"
      style={{ position: "absolute" }}
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") onClose();
      }}
    >
      <div role="dialog" aria-modal="true" aria-labelledby="start-session-title" className="lt-modal-box" style={{ width: "min(480px, 100%)" }}>
        <h2 id="start-session-title">Start a session</h2>
        <p>An interactive agent terminal in this repository. The agent finds the <code>lite_*</code> tools by itself.</p>

        <Eyebrow>Host</Eyebrow>
        <div style={{ display: "flex", gap: 8, marginBottom: 14 }}>
          <ModeButton
            label="Claude Code"
            selected={host === "claude"}
            onClick={() => setHost("claude")}
          />
          <ModeButton
            label="Diorama"
            selected={host === "diorama"}
            onClick={() => {
              setHost("diorama");
              // The engine is Diorama's own configuration, so there is no
              // second route to choose from here (#20).
              setRoute("native");
            }}
          />
        </div>

        {host === "claude" && (
          <>
            <Eyebrow>Connection</Eyebrow>
            <div style={{ display: "flex", gap: 8, marginBottom: 14 }}>
              <ModeButton label="Native" selected={route === "native"} onClick={() => setRoute("native")} />
              <ModeButton
                label="Ollama"
                selected={route === "ollama"}
                onClick={() => {
                  setRoute("ollama");
                  ensureModelsLoaded();
                }}
              />
            </div>
          </>
        )}

        {host === "diorama" && (
          <div className="lt-dim" style={{ fontSize: 11.5, marginBottom: 12 }}>
            Runs <code>diorama tui</code> against the engine your Diorama configuration points at — the model is its choice, not this app&apos;s.{" "}
            <code>diorama doctor</code> runs first: if it refuses this workspace, no tab opens and you get what it said.
          </div>
        )}

        {host === "claude" && route === "native" && (
          <>
            <Eyebrow>Model</Eyebrow>
            <select
              className="app-select lt-input"
              aria-label="Claude model"
              value={claudeModel}
              onChange={(event) => setClaudeModel(event.target.value as ClaudeModel | "default")}
              style={{ width: "100%", marginBottom: 6 }}
            >
              {CLAUDE_MODELS.map((entry) => (
                <option key={entry.value} value={entry.value}>
                  {entry.label} · {entry.hint}
                </option>
              ))}
            </select>
            <div className="lt-dim" style={{ fontSize: 11.5, marginBottom: 12 }}>
              Passed to <code>claude --model</code>. Your own session may run on any model; sub-agents never run on Opus.
            </div>
          </>
        )}

        {host === "claude" && route === "ollama" && (
          <>
            <Eyebrow>Model</Eyebrow>
            <div style={{ display: "flex", gap: 8, marginBottom: 6 }}>
              <select className="app-select lt-input" value={model} onChange={(event) => setModel(event.target.value)} style={{ flex: 1 }} aria-label="Ollama model">
                {models.length === 0 ? (
                  <option value="">{modelsLoading ? "Loading models…" : "No models available"}</option>
                ) : (
                  models.map((entry) => (
                    <option key={entry.name} value={entry.name}>
                      {entry.name}
                    </option>
                  ))
                )}
              </select>
              <button type="button" className="lt-btn" onClick={() => void refreshModels()} disabled={modelsLoading} aria-label="Refresh models">
                Refresh
              </button>
            </div>
            {modelsError && (
              <div style={{ fontSize: 12, color: "var(--crit)", marginBottom: 10 }} role="alert">
                {modelsError}
              </div>
            )}
            {!modelsError && model && (
              <div className="lt-dim" style={{ fontSize: 11.5, marginBottom: 12 }}>
                {models.find((entry) => entry.name === model)?.cloud ? "Cloud-backed model" : "Local model"}
              </div>
            )}
          </>
        )}

        {worktrees.length > 0 && (
          <>
            <Eyebrow>Working tree</Eyebrow>
            <select className="app-select lt-input" aria-label="Working tree" value={worktree} onChange={(event) => setWorktree(event.target.value)} style={{ width: "100%", marginBottom: 6 }}>
              <option value="">Main tree</option>
              {worktrees.map((entry) => (
                <option key={entry.name} value={entry.name}>
                  {entry.branch ?? entry.name} · {entry.name}
                </option>
              ))}
            </select>
            <div className="lt-dim" style={{ fontSize: 11.5, marginBottom: 12 }}>
              Code work happens in the worktree; <code>lite_*</code> calls still land in the main tree&apos;s <code>.lmbrain-lite/</code>.
            </div>
          </>
        )}

        <Eyebrow>Label (optional)</Eyebrow>
        <input className="lt-input" style={{ width: "100%" }} value={label} onChange={(event) => setLabel(event.target.value)} placeholder="Lead · login flow" aria-label="Session label" />

        {submitError && (
          <div className="lt-critbox" role="alert" style={{ marginTop: 12 }}>
            {submitError}
          </div>
        )}

        <div className="lt-modal-foot">
          <button type="button" className="lt-btn lt-btn--ghost" onClick={onClose}>
            Cancel
          </button>
          <button type="button" className="lt-btn lt-btn--primary" onClick={() => void handleStart()} disabled={disabled}>
            {submitting ? "Starting…" : "Start session"}
          </button>
        </div>
      </div>
    </div>
  );
}
