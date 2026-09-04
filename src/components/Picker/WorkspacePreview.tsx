import { useWorkspace } from "../../hooks/useWorkspace";
import { Icon } from "../Shared/Icon";
import { Pill } from "../Shared/Card";

/**
 * Right pane of the picker. Nothing selected → hint. Folder without a kit →
 * "Initialize this project brain?". A workspace with a kit opens directly, so
 * it never lands here; errors do.
 */
export function WorkspacePreview({ appVersion }: { appVersion: string | null }) {
  const { state, initializeWorkspaceKit, clearWorkspaceSelection } = useWorkspace();
  const ws = state.currentWorkspace;
  const versionLine = `${appVersion ? `v${appVersion}` : "LMBrain Lite"}${ws?.bundled_kit_version ? ` · kit ${ws.bundled_kit_version}` : ""}`;

  if (state.error && !ws) {
    return (
      <>
        <div className="lt-eyebrow">Could not open</div>
        <h2>Something went wrong</h2>
        <div className="lt-critbox" role="alert">
          {state.error}
        </div>
        <div className="lt-picker-foot">
          <button type="button" className="lt-btn lt-btn--ghost" onClick={clearWorkspaceSelection}>
            Dismiss
          </button>
          <span className="lt-dim">{versionLine}</span>
        </div>
      </>
    );
  }

  if (!ws || ws.health !== "none") {
    return (
      <>
        <div className="lt-picker-empty">
          <div className="lt-glyph">
            <Icon name="folder" size={22} />
          </div>
          <div style={{ fontWeight: 700, color: "var(--muted)" }}>Nothing selected</div>
          <div style={{ fontSize: 12.5, marginTop: 4 }}>
            Choose a repository folder or pick one of your recent workspaces. The folder is read, never uploaded.
          </div>
        </div>
        <div className="lt-picker-foot">
          <span className="lt-dim">{versionLine}</span>
        </div>
      </>
    );
  }

  return (
    <>
      <div className="lt-eyebrow lt-mono" style={{ textTransform: "none", letterSpacing: 0 }}>
        {ws.path}
      </div>
      <h2>Initialize this project brain?</h2>
      <p className="lt-muted" style={{ margin: 0, fontSize: 13.5 }}>
        No <code>.lmbrain-lite/</code> directory in <b>{ws.name}</b>. LMBrain Lite can create one from the bundled kit
        {ws.bundled_kit_version ? ` ${ws.bundled_kit_version}` : ""}.
      </p>
      <div className="lt-steps">
        <div>
          <i>1</i>
          <span>
            Copies the clean kit into <code>{ws.name}/.lmbrain-lite/</code>. It refuses to overwrite an existing one.
          </span>
        </div>
        <div>
          <i>2</i>
          <span>
            Registers <code>lmbrain-lite-mcp</code> for Claude Code, Codex, and Pi in this repository.
          </span>
        </div>
        <div>
          <i>3</i>
          <span>
            Writes a managed block into <code>AGENTS.md</code> pointing agents at <code>.lmbrain-lite/AGENT.md</code>.
          </span>
        </div>
        <div>
          <i>4</i>
          <span>Nothing else in the repository is touched. Review the new files before you commit them.</span>
        </div>
      </div>
      <div className="lt-warnbox">
        <Icon name="warning" size={15} style={{ marginTop: 1 }} />
        <span>
          After initializing, start the lead agent from Sessions and give it <code>templates/lead-bootstrap-prompt.md</code>.
        </span>
      </div>
      {ws.diagnostics.length > 0 && (
        <div style={{ marginTop: 12, display: "flex", flexDirection: "column", gap: 6 }}>
          {ws.diagnostics.map((d) => (
            <div key={d.id} style={{ display: "flex", gap: 8, alignItems: "center", fontSize: 12.5 }}>
              <Pill kind={d.severity === "error" ? "crit" : d.severity === "warning" ? "warn" : "neutral"}>{d.severity}</Pill>
              <span className="lt-muted">{d.message}</span>
            </div>
          ))}
        </div>
      )}
      {state.error && (
        <div className="lt-critbox" role="alert" style={{ marginTop: 12 }}>
          {state.error}
        </div>
      )}
      <div className="lt-picker-foot">
        <button type="button" className="lt-btn lt-btn--primary" onClick={() => void initializeWorkspaceKit(ws.path)}>
          <Icon name="plus" size={14} />
          Initialize LMBrain Lite kit
        </button>
        <button type="button" className="lt-btn lt-btn--ghost" onClick={clearWorkspaceSelection}>
          Cancel
        </button>
        <span className="lt-dim">reads only · no upload</span>
      </div>
    </>
  );
}
