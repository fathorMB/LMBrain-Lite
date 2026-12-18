import { useWorkspace } from "../../hooks/useWorkspace";
import { Icon } from "../Shared/Icon";
import { Pill } from "../Shared/Card";

/**
 * Right pane of the picker. Nothing selected → hint. Folder without a kit →
 * "Initialize this project brain?". A workspace with a kit opens directly, so
 * it never lands here; errors do.
 */
export function WorkspacePreview({ appVersion }: { appVersion: string | null }) {
  const { state, initializeWorkspaceKit, takeoverStandardProject, clearWorkspaceSelection } = useWorkspace();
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

  const standard = ws.standard_project;
  if (standard) {
    // An LMBrain standard project: never a bare initialize beside it (#23).
    const specs = standard.specs_by_state.filter((state) => state.count > 0);
    return (
      <>
        <div className="lt-eyebrow lt-mono" style={{ textTransform: "none", letterSpacing: 0 }}>
          {ws.path}
        </div>
        <h2>Take over as a Lite project?</h2>
        <p className="lt-muted" style={{ margin: 0, fontSize: 13.5 }}>
          <b>{ws.name}</b> is an LMBrain standard project (<code>.lmbrain/</code>) with no <code>.lmbrain-lite/</code>. The two kits are not versions of one another, so this is a
          translation: the app does the mechanical part, the agent does the rest through <code>lite_*</code> tools, and <code>.lmbrain/</code> stays exactly where it is.
        </p>
        <div className="lt-takeover-inventory" role="table" aria-label="Standard project inventory">
          <div className="lt-takeover-row">
            <span>Milestones</span>
            <span>
              {standard.milestones.length}
              {standard.milestones.length > 0 ? ` · ${standard.milestones.map((m) => m.id).join(", ")}` : ""}
            </span>
          </div>
          <div className="lt-takeover-row">
            <span>Specs</span>
            <span>{specs.length ? specs.map((state) => `${state.family} ${state.count}`).join(" · ") : "none"}</span>
          </div>
          <div className="lt-takeover-row">
            <span>Carried as files</span>
            <span>{standard.carried.map((family) => `${family.family} ${family.count}`).join(" · ")}</span>
          </div>
          <div className="lt-takeover-row lt-takeover-row--warn">
            <span>No destination in Lite</span>
            <span>{standard.left_behind.length ? standard.left_behind.map((family) => `${family.family} ${family.count}`).join(" · ") : "nothing"}</span>
          </div>
        </div>
        <div className="lt-steps">
          <div>
            <i>1</i>
            <span>
              Creates <code>.lmbrain-lite/</code> from the bundled kit{ws.bundled_kit_version ? ` ${ws.bundled_kit_version}` : ""} and records the kit baseline.
            </span>
          </div>
          <div>
            <i>2</i>
            <span>
              Copies <code>knowledge/</code>, <code>skills/</code>, <code>design/</code> and <code>reports/</code> across. Reviews, debts, decisions, profiles, handoffs, MCP specs and the contract stay in the archive.
            </span>
          </div>
          <div>
            <i>3</i>
            <span>
              Registers <code>lmbrain-lite-mcp</code> and repoints the managed block in <code>AGENTS.md</code> at <code>.lmbrain-lite/AGENT.md</code>.
            </span>
          </div>
          <div>
            <i>4</i>
            <span>Writes nothing else, and nothing under <code>.lmbrain/</code>. Milestones and tasks come next, from the agent.</span>
          </div>
        </div>
        <div className="lt-warnbox">
          <Icon name="warning" size={15} style={{ marginTop: 1 }} />
          <span>Afterwards, Pulse offers the take-over prompt: the lead converts the roadmap, the specs and STATUS.md through the tools, so it all lands in the log.</span>
        </div>
        {state.error && (
          <div className="lt-critbox" role="alert" style={{ marginTop: 12 }}>
            {state.error}
          </div>
        )}
        <div className="lt-picker-foot">
          <button type="button" className="lt-btn lt-btn--primary" onClick={() => void takeoverStandardProject(ws.path)}>
            <Icon name="arrow" size={14} />
            Take over as a Lite project
          </button>
          <button type="button" className="lt-btn lt-btn--ghost" onClick={clearWorkspaceSelection}>
            Cancel
          </button>
          <span className="lt-dim">.lmbrain/ is read, never written</span>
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
      <div className="lt-set-version" style={{ marginTop: 16 }}>
        <span className="lt-set-version-label">Project profile</span>
        <span className="lt-set-version-value">The agent decides</span>
        <span className="lt-dim">Standard, or gamedev for Unity, Godot, Unreal or a custom engine, during bootstrap</span>
      </div>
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
            Registers <code>lmbrain-lite-mcp</code> for Claude Code and Codex in this repository.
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
          After initializing, start the lead agent in a terminal at the project root and give it <code>templates/lead-bootstrap-prompt.md</code>.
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
