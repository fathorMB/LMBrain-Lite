import { useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import type { AgentHost, ModelRoute } from "../../types";
import { Card, Eyebrow } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { SessionTerminal } from "./SessionTerminal";
import { SessionTab } from "./SessionTab";
import { EmptySessionsState } from "./EmptySessionsState";
import { NewSessionModal } from "./NewSessionModal";
import "./sessions.css";

interface SessionsViewProps {
  active: boolean;
}

const STARTERS: Array<{ title: string; text: string; hint: string }> = [
  {
    title: "Lead bootstrap prompt",
    hint: "First session in a fresh kit",
    text: "Read .lmbrain-lite/templates/lead-bootstrap-prompt.md and follow it.",
  },
  {
    title: "Resume the active milestone",
    hint: "Any later session",
    text: "Read .lmbrain-lite/templates/resume-milestone-prompt.md and follow it.",
  },
  {
    title: "Invite a dreaming session",
    hint: "Bounded observation pass · writes only to the dream journal",
    text: "Read .lmbrain-lite/templates/dreaming-session-prompt.md and follow it.",
  },
  {
    title: "Carve out an isolated feature",
    hint: "Hand a slice to a second agent · review it here after",
    text: "Read .lmbrain-lite/templates/carve-out-prompt.md and follow it.",
  },
];

export function SessionsView({ active }: SessionsViewProps) {
  const { state, createSession, closeSession, setActiveSession, showToast } = useWorkspace();
  const [modalOpen, setModalOpen] = useState(false);

  const handleCreateSession = async (params: { host: AgentHost; route: ModelRoute; model?: string; label?: string }) => {
    await createSession({
      host: params.host,
      route: params.route,
      model: params.model,
      codex_bin: params.host === "codex" ? localStorage.getItem("lmbrain.codexBin")?.trim() || undefined : undefined,
      label: params.label,
    });
    setModalOpen(false);
  };

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      showToast("Copied. Paste it into the agent session.");
    } catch {
      showToast("Could not copy to the clipboard.");
    }
  };

  return (
    <div className="lt-sessions">
      <div className="lt-sessions-side">
        <Card flat style={{ padding: 10, display: "flex", flexDirection: "column", minHeight: 0, flex: state.sessions.length ? 1 : "none" }}>
          <Eyebrow style={{ padding: "6px 8px 4px" }}>
            Sessions · {state.sessions.length}
          </Eyebrow>
          <div className="lt-sessions-list">
            {state.sessions.length === 0 && (
              <div className="lt-empty" style={{ padding: "4px 8px 8px" }}>
                None yet. You start every session; nothing runs on its own.
              </div>
            )}
            {state.sessions.map((session) => (
              <SessionTab
                key={session.id}
                session={session}
                active={session.id === state.activeSessionId}
                onSelect={() => setActiveSession(session.id)}
                onClose={() => void closeSession(session.id)}
              />
            ))}
          </div>
        </Card>
        <button type="button" className="lt-btn lt-btn--primary" style={{ justifyContent: "center", padding: "10px 14px" }} aria-label="New session" onClick={() => setModalOpen(true)}>
          <Icon name="plus" size={14} />
          New session
        </button>
        <Card flat className="lt-starters">
          <Eyebrow>Start with</Eyebrow>
          <div className="lt-list">
            {STARTERS.map((starter) => (
              <div className="lt-item" key={starter.title}>
                <div className="lt-item-grow">
                  <div className="lt-item-t">{starter.title}</div>
                  <div className="lt-item-s">{starter.hint}</div>
                </div>
                <button type="button" className="lt-btn lt-btn--ghost" aria-label={`Copy ${starter.title}`} onClick={() => void copy(starter.text)}>
                  Copy
                </button>
              </div>
            ))}
          </div>
        </Card>
      </div>

      <div className="lt-term-wrap">
        {state.sessions.length === 0 && <EmptySessionsState active={active} onCreate={() => setModalOpen(true)} />}
        {state.sessions.map((session) => {
          const sessionActive = session.id === state.activeSessionId;
          return (
            <div key={session.id} aria-hidden={!sessionActive} style={{ position: "absolute", inset: 0, display: sessionActive ? "flex" : "none", flexDirection: "column" }}>
              <SessionTerminal sessionId={session.id} active={active && sessionActive} host={session.host} />
            </div>
          );
        })}
      </div>

      <NewSessionModal isOpen={modalOpen} onClose={() => setModalOpen(false)} onSubmit={handleCreateSession} />
    </div>
  );
}
