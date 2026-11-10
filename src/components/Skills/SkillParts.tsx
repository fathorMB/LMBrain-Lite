import { type CSSProperties } from "react";
import { MarkdownRenderer } from "../../lib/markdown";
import { relativeTime } from "../../lib/logTime";
import type { LogEntry, Skill } from "../../types";
import { Icon } from "../Shared/Icon";
import { DetailDrawer, EmptyState } from "../Viz";
import { RISK_COLOR, isActive, kindIcon, kindOf, procedureLead, riskOf } from "./model";

export function SkillCard({ skill, mentions, selected, onOpen }: { skill: Skill; mentions: number; selected: boolean; onOpen: () => void }) {
  const risk = riskOf(skill);
  const kind = kindOf(skill);
  const lead = procedureLead(skill.body);
  const active = isActive(skill);
  const style = { "--skill-risk": RISK_COLOR[risk] } as CSSProperties;
  return (
    <button
      type="button"
      className={["lt-skill", `lt-skill--${risk}`, active ? "" : "is-inactive", selected ? "is-selected" : ""].filter(Boolean).join(" ")}
      style={style}
      aria-label={`${skill.id} ${skill.title}: ${risk === "unknown" ? "no risk set" : `${risk} risk`}, ${kind}, ${active ? "active" : skill.status}${skill.malformed ? ", needs repair" : ""}. Open the procedure`}
      aria-pressed={selected}
      onClick={onOpen}
    >
      <span className="lt-skill-head">
        <span className="lt-skill-icon" aria-hidden="true">
          <Icon name={kindIcon(kind)} size={14} />
        </span>
        <span className="lt-skill-id lt-mono">{skill.id}</span>
        <span className="lt-skill-kind">{kind}</span>
        <span className={`lt-skill-status${active ? " is-active" : ""}`}>{active ? "active" : skill.status}</span>
      </span>
      <span className="lt-skill-title">{skill.title}</span>
      <span className="lt-skill-lead">{lead ?? "No procedure text yet."}</span>
      <span className="lt-skill-meta">
        <span className="lt-skill-risk">{risk === "unknown" ? "risk not set" : `${risk} risk`}</span>
        {skill.commands.length > 0 && (
          <span>
            <Icon name="code_analysis" size={11} /> {skill.commands.length} {skill.commands.length === 1 ? "command" : "commands"}
          </span>
        )}
        {mentions > 0 && <span className="lt-skill-used">used {mentions}× in the log</span>}
        {skill.malformed && <span className="lt-skill-bad">needs repair</span>}
      </span>
    </button>
  );
}

function CopyButton({ text, label, onCopy }: { text: string; label: string; onCopy: (text: string) => void }) {
  return (
    <button type="button" className="lt-btn lt-btn--ghost lt-btn--icon" aria-label={label} title={label} onClick={() => onCopy(text)}>
      <Icon name="content_copy" size={13} />
    </button>
  );
}

export function SkillDrawer({ skill, mentions, onClose, onCopy, onOpenFile }: { skill: Skill; mentions: LogEntry[]; onClose: () => void; onCopy: (text: string) => void; onOpenFile: () => void }) {
  const risk = riskOf(skill);
  return (
    <DetailDrawer
      className="lt-skill-drawer"
      title={skill.title}
      subtitle={`${skill.id} · ${kindOf(skill)} · ${risk === "unknown" ? "risk not set" : `${risk} risk`} · ${isActive(skill) ? "active" : skill.status}`}
      ariaLabel="Skill details"
      onClose={onClose}
      tabs={[
        {
          id: "procedure",
          label: "Procedure",
          content: (
            <>
              {skill.malformed && (
                <p className="lt-critbox" role="alert">
                  The frontmatter of this skill does not parse. The page shows the fields that it could read.
                </p>
              )}
              {skill.commands.length > 0 && (
                <section className="lt-skill-commands" aria-label="Commands">
                  <header>
                    <h4>Commands</h4>
                    <CopyButton text={skill.commands.join("\n")} label="Copy all commands" onCopy={onCopy} />
                  </header>
                  <ol>
                    {skill.commands.map((command, index) => (
                      <li key={`${index}:${command}`}>
                        <code>{command}</code>
                        <CopyButton text={command} label={`Copy: ${command}`} onCopy={onCopy} />
                      </li>
                    ))}
                  </ol>
                </section>
              )}
              {skill.body.trim() ? <MarkdownRenderer className="lt-skill-body" content={skill.body} /> : <EmptyState compact title="No procedure text" hint="The file has only its frontmatter." />}
            </>
          ),
        },
        {
          id: "facts",
          label: "Facts",
          content: (
            <dl className="lt-skill-facts">
              <div>
                <dt>Applies to</dt>
                <dd>{skill.applies_to.length > 0 ? skill.applies_to.map((item) => <span key={item} className="lt-chip">{item}</span>) : "—"}</dd>
              </div>
              <div>
                <dt>Tags</dt>
                <dd>{skill.tags.length > 0 ? skill.tags.map((tag) => <span key={tag} className="lt-chip">{tag}</span>) : "—"}</dd>
              </div>
              <div>
                <dt>Updated</dt>
                <dd>{skill.updated ?? "—"}</dd>
              </div>
              <div>
                <dt>File</dt>
                <dd>
                  <code>{skill.path}</code>
                  <button type="button" className="lt-btn lt-btn--ghost" onClick={onOpenFile}>
                    Open the file
                  </button>
                </dd>
              </div>
            </dl>
          ),
        },
        {
          id: "log",
          label: `In the log · ${mentions.length}`,
          content:
            mentions.length === 0 ? (
              <EmptyState compact title="Not in the log yet" hint={`No log line names ${skill.id}. The lead names the skill when it uses it.`} />
            ) : (
              <ol className="lt-skill-log">
                {mentions.map((entry, index) => (
                  <li key={`${entry.timestamp}:${index}`}>
                    <time dateTime={entry.timestamp}>{relativeTime(entry.timestamp)}</time>
                    <span className="lt-mono lt-dim">{entry.by}</span>
                    <span>{entry.message}</span>
                  </li>
                ))}
              </ol>
            ),
        },
      ]}
    />
  );
}

export function SkillsEmpty() {
  return (
    <EmptyState
      className="lt-skills-empty"
      illustration={<Icon name="skills" size={28} />}
      title="No skills yet"
      hint={
        <>
          A skill is a Markdown procedure for project work that the lead does again: run the tests, release, check a migration. The lead and its sub-agents read it. <b>The app never runs it.</b>
        </>
      }
      action={
        <ol className="lt-skills-steps">
          <li>
            Ask the lead to write one from <code>.lmbrain-lite/templates/skill.md</code> when it repeats a task.
          </li>
          <li>
            Each skill is one <code>.md</code> file in <code>.lmbrain-lite/skills/</code>, with an id, a kind, a risk and its commands in the frontmatter.
          </li>
          <li>The page shows it here, with its procedure and the log lines that name it.</li>
        </ol>
      }
    />
  );
}
