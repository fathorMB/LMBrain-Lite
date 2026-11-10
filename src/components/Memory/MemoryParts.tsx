import { useState } from "react";
import { MarkdownRenderer } from "../../lib/markdown";
import { openMemoryEvidence } from "../../lib/commands";
import type { MemoryEncounter, ProjectMemory } from "../../types";
import { Pill } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { DetailDrawer, actorColor, useElementSize } from "../Viz";
import { describeStrip, encounterStrip, memoryTime, relationshipColor, remoteHost, seenAgo, staleness } from "./model";

const STRIP_HEIGHT = 22;
/** The width before the first measurement, and in tests. */
const STRIP_FALLBACK = 220;

/** The encounters as dots on a time line from the first encounter (left) to now (right). The dots draw in once. */
export function EncounterStrip({ memory }: { memory: ProjectMemory }) {
  const [ref, size] = useElementSize<HTMLSpanElement>();
  const width = size.width || STRIP_FALLBACK;
  const dots = encounterStrip(memory.encounters);
  const pad = 6;
  const x = (share: number) => pad + share * (width - pad * 2);
  return (
    <span ref={ref} className="lt-mem-strip-box">
      <svg className="lt-mem-strip" width={width} height={STRIP_HEIGHT} viewBox={`0 0 ${width} ${STRIP_HEIGHT}`} role="img" aria-label={describeStrip(memory)}>
        <line className="lt-mem-strip-axis" x1={pad} x2={width - pad} y1={STRIP_HEIGHT / 2} y2={STRIP_HEIGHT / 2} />
        {dots.map((dot, index) => (
          <circle
            key={`${dot.encounter.timestamp}-${index}`}
            className={`lt-mem-strip-dot lt-mem-strip-dot--${dot.encounter.trigger}`}
            cx={x(dot.x)}
            cy={STRIP_HEIGHT / 2}
            r={4}
            style={{ ["--i" as string]: index }}
          />
        ))}
        <circle className="lt-mem-strip-now" cx={width - pad} cy={STRIP_HEIGHT / 2} r={2} />
      </svg>
    </span>
  );
}

export function MemoryCard({ memory, index, selected, onOpen }: { memory: ProjectMemory; index: number; selected: boolean; onOpen: () => void }) {
  const host = remoteHost(memory.remote_url);
  const fade = staleness(memory.last_seen);
  return (
    <button
      type="button"
      className={`lt-mem-card${selected ? " lt-mem-card--selected" : ""}${memory.status === "archived" ? " lt-mem-card--archived" : ""}`}
      style={{ ["--i" as string]: index, ["--rel" as string]: relationshipColor(memory.relationship), opacity: fade }}
      aria-label={`Open ${memory.id}: ${memory.name}`}
      aria-pressed={selected}
      onClick={onOpen}
    >
      <div className="lt-mem-card-head">
        <span className="lt-mem-rel">{memory.relationship}</span>
        {memory.status === "archived" && <Pill kind="neutral">archived</Pill>}
        {memory.malformed && <Pill kind="crit">malformed</Pill>}
        <span className="lt-mono lt-mem-id">{memory.id}</span>
      </div>
      <h3 className="lt-mem-name">{memory.name}</h3>
      <div className="lt-mem-where">
        {host && (
          <span>
            <Icon name="repository" size={11} />
            {host}
          </span>
        )}
        <span className={`lt-mem-local${memory.available ? "" : " lt-mem-local--off"}`} title={memory.repository_path}>
          <Icon name="folder" size={11} />
          {memory.available ? "local copy" : "no local copy"}
        </span>
      </div>
      <p className="lt-mem-summary">{memory.summary || "No readable summary."}</p>
      {memory.tags.length > 0 && (
        <div className="lt-mem-tags">
          {memory.tags.map((tag) => (
            <span key={tag}>#{tag}</span>
          ))}
        </div>
      )}
      <EncounterStrip memory={memory} />
      <div className="lt-mem-foot">
        <span>
          <b>{memory.encounter_count}</b> {memory.encounter_count === 1 ? "encounter" : "encounters"}
        </span>
        <span>last seen {seenAgo(memory.last_seen)}</span>
      </div>
    </button>
  );
}

function formatWhen(value: string): string {
  const at = memoryTime(value);
  return at ? at.toLocaleString("en-US", { month: "short", day: "numeric", year: "numeric", hour: "2-digit", minute: "2-digit" }) : value;
}

function Encounter({ memory, encounter, onOpenEvidence }: { memory: ProjectMemory; encounter: MemoryEncounter; onOpenEvidence: (path: string) => void }) {
  return (
    <li className="lt-mem-enc">
      <div className="lt-mem-enc-head">
        <span className={`lt-mem-enc-trigger lt-mem-enc-trigger--${encounter.trigger}`}>{encounter.trigger}</span>
        <time dateTime={encounter.timestamp}>{formatWhen(encounter.timestamp)}</time>
        <span className="lt-mem-enc-actor" style={{ color: actorColor(encounter.actor) }}>
          {encounter.actor}
        </span>
      </div>
      <p className="lt-mem-enc-obs">{encounter.observation}</p>
      <div className="lt-mem-enc-meta">
        {encounter.context && <span>context {encounter.context}</span>}
        <span>
          {encounter.branch ?? "detached"} @ <code>{encounter.commit?.slice(0, 7) ?? "unknown"}</code>
        </span>
        <span>{encounter.dirty ? "dirty tree" : "clean tree"}</span>
      </div>
      {encounter.evidence.length > 0 && (
        <ul className="lt-mem-evidence" aria-label="Evidence">
          {encounter.evidence.map((evidence) => (
            <li key={`${evidence.path}-${evidence.note}`}>
              {memory.available ? (
                <button type="button" onClick={() => onOpenEvidence(evidence.path)} aria-label={`Open ${evidence.path} in the local copy`}>
                  <Icon name="open_in_new" size={11} />
                  <code>{evidence.path}</code>
                </button>
              ) : (
                <code title="The local copy is not available on this machine">{evidence.path}</code>
              )}
              <span>{evidence.note}</span>
            </li>
          ))}
        </ul>
      )}
    </li>
  );
}

/** The detail of a record: summary, every encounter with its evidence, and the provenance. */
export function MemoryDrawer({ memory, onClose, onError }: { memory: ProjectMemory; onClose: () => void; onError: (message: string) => void }) {
  const [tab, setTab] = useState("summary");
  const encounters = [...memory.encounters].sort((a, b) => (memoryTime(b.timestamp)?.getTime() ?? 0) - (memoryTime(a.timestamp)?.getTime() ?? 0));
  const openEvidence = (path: string) => {
    openMemoryEvidence(memory.id, path).catch((error: unknown) => onError(error instanceof Error ? error.message : String(error)));
  };
  return (
    <DetailDrawer
      overlay
      className="lt-mem-drawer"
      ariaLabel={`${memory.id} ${memory.name}`}
      title={
        <span className="lt-mem-drawer-title">
          <span className="lt-mem-rel" style={{ ["--rel" as string]: relationshipColor(memory.relationship) }}>
            {memory.relationship}
          </span>
          {memory.name}
        </span>
      }
      subtitle={`${memory.id} · ${describeStrip(memory)}`}
      onClose={onClose}
      activeTab={tab}
      onTabChange={setTab}
      tabs={[
        {
          id: "summary",
          label: "Summary",
          content: (
            <div className="lt-mem-pane">
              {memory.relevance && <p className="lt-mem-relevance">{memory.relevance}</p>}
              <MarkdownRenderer content={memory.body || "_No readable memory._"} className="lt-mem-body" />
            </div>
          ),
        },
        {
          id: "encounters",
          label: `Encounters ${memory.encounters.length}`,
          content: (
            <ol className="lt-mem-encs">
              {encounters.map((encounter, index) => (
                <Encounter key={`${encounter.timestamp}-${index}`} memory={memory} encounter={encounter} onOpenEvidence={openEvidence} />
              ))}
            </ol>
          ),
        },
        {
          id: "provenance",
          label: "Provenance",
          content: (
            <dl className="lt-mem-prov">
              <dt>Status</dt>
              <dd>{memory.status === "archived" ? "archived: the lead keeps it for the history, it is not in the digest" : "active"}</dd>
              <dt>Repository path</dt>
              <dd>
                <code>{memory.repository_path || "unavailable"}</code>
                {!memory.available && <span className="lt-dim"> · not on this machine</span>}
              </dd>
              <dt>Remote</dt>
              <dd>
                <code>{memory.remote_url || "none"}</code>
              </dd>
              <dt>Created</dt>
              <dd>{formatWhen(memory.created)}</dd>
              <dt>Updated</dt>
              <dd>{formatWhen(memory.updated)}</dd>
              <dt>Record</dt>
              <dd>
                <code>{memory.path}</code>
              </dd>
            </dl>
          ),
        },
      ]}
    />
  );
}
