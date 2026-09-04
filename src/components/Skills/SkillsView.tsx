import { useMemo, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import type { Skill } from "../../types";
import { Card, Empty, Eyebrow, Pill } from "../Shared/Card";

const RISK_KIND: Record<string, string> = { low: "done", medium: "warn", high: "crit" };

export function SkillsView() {
  const { state, openDetailArtifact } = useWorkspace();
  const [kindFilter, setKindFilter] = useState("all");

  const kinds = useMemo(() => {
    const values = state.skills.map((skill) => skill.kind?.trim()).filter((kind): kind is string => Boolean(kind));
    return ["all", ...Array.from(new Set(values)).sort()];
  }, [state.skills]);

  const skills = state.skills.filter((skill) => kindFilter === "all" || skill.kind === kindFilter);

  return (
    <div style={{ height: "100%", overflow: "auto", padding: "24px 26px 40px" }} className="lt-stack">
      <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
        <span className="lt-dim" style={{ fontSize: 12.5 }}>
          {state.skills.length} runbook{state.skills.length === 1 ? "" : "s"} under <code>.lmbrain-lite/skills/</code>. Read by agents, never executed by the app.
        </span>
        {kinds.length > 2 && (
          <select className="app-select lt-input" value={kindFilter} onChange={(event) => setKindFilter(event.target.value)} style={{ marginLeft: "auto" }}>
            {kinds.map((kind) => (
              <option key={kind} value={kind}>
                {kind === "all" ? "All kinds" : kind}
              </option>
            ))}
          </select>
        )}
      </div>
      {skills.length === 0 ? (
        <Card dashed flat>
          <Empty>
            No skills yet. Ask the agent to write one from <code>templates/skill.md</code> for anything it repeats: tests, release, migrations.
          </Empty>
        </Card>
      ) : (
        <div className="lt-grid lt-g3e">
          {skills.map((skill) => (
            <SkillCard key={skill.path} skill={skill} onOpen={() => openDetailArtifact({ title: skill.title, path: skill.path })} />
          ))}
        </div>
      )}
    </div>
  );
}

function SkillCard({ skill, onOpen }: { skill: Skill; onOpen: () => void }) {
  const risk = skill.risk?.toLowerCase();
  return (
    <Card onClick={onOpen} role="button" style={{ cursor: "pointer" }}>
      <Eyebrow>
        {skill.id}
        {skill.kind ? ` · ${skill.kind}` : ""}
        {risk ? (
          <>
            {" · "}
            <span style={{ color: `var(--${risk === "low" ? "good" : risk === "high" ? "crit" : "warn"})` }}>{risk} risk</span>
          </>
        ) : null}
      </Eyebrow>
      <h3>{skill.title}</h3>
      <div style={{ display: "flex", gap: 6, flexWrap: "wrap", margin: "6px 0 10px" }}>
        <Pill kind={skill.status === "active" ? "done" : "neutral"}>{skill.status}</Pill>
        {risk && <Pill kind={RISK_KIND[risk] ?? "neutral"}>{risk}</Pill>}
        {skill.malformed && <Pill kind="crit">malformed</Pill>}
      </div>
      {skill.applies_to.length > 0 && (
        <div className="lt-muted" style={{ fontSize: 12.5, marginBottom: 8 }}>
          Applies to {skill.applies_to.join(", ")}
        </div>
      )}
      {skill.commands.length > 0 ? (
        <pre className="lt-mono" style={{ margin: 0, background: "#070a0e", border: "1px solid var(--line)", borderRadius: 8, padding: "10px 12px", overflowX: "auto" }}>
          {skill.commands.slice(0, 4).join("\n")}
          {skill.commands.length > 4 ? "\n…" : ""}
        </pre>
      ) : (
        <div className="lt-dim" style={{ fontSize: 12 }}>
          No commands declared.
        </div>
      )}
    </Card>
  );
}
