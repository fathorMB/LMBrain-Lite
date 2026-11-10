import "./SkillsView.css";
import { useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getProjectLog } from "../../lib/commands";
import type { LogEntry } from "../../types";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile } from "../Viz";
import { SkillCard, SkillDrawer, SkillsEmpty } from "./SkillParts";
import { RISKS, RISK_COLOR, countBy, isActive, kindOf, logMentions, matchesFilter, matchesSkill, riskOf } from "./model";

/** The log lines that the page reads to find the use of each skill. */
const LOG_DEPTH = 500;

/** Skills (#50): the procedures of the project as cards, with filters and the procedure in a drawer. Read-only. */
export function SkillsView() {
  const { state, openDetailArtifact, showToast } = useWorkspace();
  const skills = state.skills;
  const [log, setLog] = useState<LogEntry[]>([]);
  const [query, setQuery] = useState("");
  const [risks, setRisks] = useState<string[]>([]);
  const [kinds, setKinds] = useState<string[]>([]);
  const [status, setStatus] = useState(CHIP_ALL);
  const [selectedPath, setSelectedPath] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    getProjectLog(LOG_DEPTH)
      .then((entries) => {
        if (alive) setLog(entries ?? []);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [skills]);

  const mentions = new Map(skills.map((skill) => [skill.path, logMentions(skill, log)]));
  const shown = skills.filter((skill) => matchesSkill(skill, query) && matchesFilter(skill, { risks, kinds, status }));
  const riskCounts = countBy(skills, riskOf);
  const kindCounts = countBy(skills, kindOf);
  const active = skills.filter(isActive).length;
  const selected = skills.find((skill) => skill.path === selectedPath) ?? null;

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      showToast("Copied.");
    } catch {
      showToast("The clipboard is not available.");
    }
  };

  return (
    <div className="lt-skills">
      <div className="lt-skills-main">
        <header className="lt-skills-head">
          <Icon name="visibility" size={14} />
          <span>
            Read-only. The procedures in <code>.lmbrain-lite/skills/</code> are for the lead and its sub-agents. The app never runs them.
          </span>
        </header>

        {skills.length === 0 ? (
          <SkillsEmpty />
        ) : (
          <>
            <div className="lt-skills-kpis">
              <KpiTile label="Skills" value={skills.length} hint={`${kindCounts.size} ${kindCounts.size === 1 ? "kind" : "kinds"}`} />
              <KpiTile label="Active" value={active} color="var(--good)" hint={`${skills.length - active} not active`} />
              <KpiTile label="High risk" value={riskCounts.get("high") ?? 0} color="var(--crit)" hint="read twice before use" />
              <KpiTile label="Used in the log" value={skills.filter((skill) => (mentions.get(skill.path)?.length ?? 0) > 0).length} color="var(--violet)" hint={`in the last ${LOG_DEPTH} lines`} />
            </div>

            <div className="lt-skills-filters">
              <label className="lt-skills-search">
                <Icon name="search" size={13} />
                <input type="search" value={query} placeholder="Search skills, commands, tags…" aria-label="Search the skills" onChange={(event) => setQuery(event.target.value)} />
              </label>
              <ChipFilter label="Risk" multiple value={risks} onChange={setRisks} options={[...RISKS, "unknown" as const].filter((risk) => riskCounts.has(risk)).map((risk) => ({ value: risk, label: risk === "unknown" ? "not set" : risk, count: riskCounts.get(risk), color: RISK_COLOR[risk] }))} />
              <ChipFilter label="Verification" multiple value={kinds} onChange={setKinds} options={[...kindCounts.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([value, count]) => ({ value, count }))} />
              <ChipFilter
                label="Status"
                value={status}
                onChange={setStatus}
                allLabel="All"
                allCount={skills.length}
                options={[
                  { value: "active", count: active },
                  { value: "inactive", label: "not active", count: skills.length - active },
                ]}
              />
            </div>

            {shown.length === 0 ? (
              <EmptyState compact title="No skills match" hint="Clear a chip or change the search." />
            ) : (
              <div className="lt-skills-grid lt-stagger" aria-label={`${shown.length} skills`}>
                {shown.map((skill) => (
                  <SkillCard key={skill.path} skill={skill} mentions={mentions.get(skill.path)?.length ?? 0} selected={skill.path === selectedPath} onOpen={() => setSelectedPath((current) => (current === skill.path ? null : skill.path))} />
                ))}
              </div>
            )}
          </>
        )}
      </div>
      {selected && (
        <SkillDrawer
          key={selected.path}
          skill={selected}
          mentions={mentions.get(selected.path) ?? []}
          onClose={() => setSelectedPath(null)}
          onCopy={(text) => void copy(text)}
          onOpenFile={() => openDetailArtifact({ title: selected.title, path: selected.path })}
        />
      )}
    </div>
  );
}
