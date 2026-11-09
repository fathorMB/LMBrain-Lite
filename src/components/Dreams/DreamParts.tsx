import { MarkdownRenderer } from "../../lib/markdown";
import type { Dream } from "../../types";
import { Pill } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { DetailDrawer } from "../Viz";
import { ageDays, ageLabel, artifactLink, classificationIcon, classificationLabel, confidenceLevel, preview, type ArtifactLink } from "./model";

/** Three steps for low, medium and high. The text says the level too. */
export function ConfidenceMeter({ confidence }: { confidence: string }) {
  const level = confidenceLevel(confidence);
  return (
    <span className={`lt-dream-meter lt-dream-meter--${level}`} role="img" aria-label={level ? `${confidence} confidence` : "confidence unknown"}>
      {[1, 2, 3].map((step) => (
        <i key={step} className={step <= level ? "on" : undefined} />
      ))}
      <span aria-hidden="true">{level ? confidence : "?"}</span>
    </span>
  );
}

export function DreamCard({ dream, index, selected, onOpen }: { dream: Dream; index: number; selected: boolean; onOpen: () => void }) {
  const level = confidenceLevel(dream.confidence);
  return (
    <button
      type="button"
      className={`lt-dream-card lt-dream-card--c${level}${selected ? " lt-dream-card--selected" : ""}${dream.status === "discarded" ? " lt-dream-card--discarded" : ""}`}
      style={{ ["--i" as string]: index }}
      aria-label={`Open ${dream.id}: ${dream.title}`}
      aria-pressed={selected}
      onClick={onOpen}
    >
      <span className="lt-dream-card-head">
        <span className={`lt-dream-kind lt-dream-kind--${dream.classification}`} title={classificationLabel(dream.classification)}>
          <Icon name={classificationIcon(dream.classification)} size={13} />
        </span>
        <span className="lt-mono lt-dream-id">{dream.id}</span>
        {dream.malformed && <Pill kind="crit">malformed</Pill>}
        <span className="lt-dream-age">{ageLabel(ageDays(dream))}</span>
      </span>
      <span className="lt-dream-title">{dream.title}</span>
      <span className="lt-dream-preview">{preview(dream.body)}</span>
      <span className="lt-dream-card-foot">
        {dream.area && <span className="lt-dream-area">{dream.area}</span>}
        <ConfidenceMeter confidence={dream.confidence} />
      </span>
    </button>
  );
}

export function DreamRow({ dream, selected, onOpen }: { dream: Dream; selected: boolean; onOpen: () => void }) {
  return (
    <button type="button" className={`lt-dream-row${selected ? " lt-dream-row--selected" : ""}`} aria-label={`Open ${dream.id}: ${dream.title}`} aria-pressed={selected} onClick={onOpen}>
      <span className={`lt-dream-kind lt-dream-kind--${dream.classification}`}>
        <Icon name={classificationIcon(dream.classification)} size={13} />
      </span>
      <span className="lt-mono lt-dream-id">{dream.id}</span>
      <span className="lt-dream-title">{dream.title}</span>
      <span className="lt-dream-status">{dream.malformed ? "malformed" : dream.status}</span>
      <span className="lt-dream-area">{dream.area ?? "—"}</span>
      <ConfidenceMeter confidence={dream.confidence} />
      <span className="lt-dream-age">{ageLabel(ageDays(dream))}</span>
    </button>
  );
}

const LINK_ICON: Record<ArtifactLink["kind"], string> = { roadmap: "roadmap", code: "code_analysis", wiki: "wiki", text: "article" };
const LINK_HINT: Record<ArtifactLink["kind"], string> = { roadmap: "Open on the Roadmap", code: "Open in Code analysis", wiki: "Open in the Wiki", text: "" };

export interface DreamDrawerProps {
  dream: Dream;
  onClose: () => void;
  onFollow: (link: ArtifactLink) => void;
  onCopyPrompt: () => void;
}

/** The record of a dream: its text, where it points, its provenance, and the prompt that asks the lead to plan it. */
export function DreamDrawer({ dream, onClose, onFollow, onCopyPrompt }: DreamDrawerProps) {
  const links = dream.related_artifacts.map(artifactLink);
  return (
    <DetailDrawer
      overlay
      className="lt-dream-drawer"
      ariaLabel={`${dream.id} ${dream.title}`}
      title={dream.title}
      subtitle={
        <span className="lt-dream-drawer-sub">
          <span className="lt-mono">{dream.id}</span>
          <span>{dream.malformed ? "malformed" : dream.status}</span>
          <span>{classificationLabel(dream.classification)}</span>
          {dream.area && <span>{dream.area}</span>}
          <ConfidenceMeter confidence={dream.confidence} />
        </span>
      }
      onClose={onClose}
      footer={
        <div className="lt-dream-plan">
          <button type="button" className="lt-btn lt-btn--primary" onClick={onCopyPrompt}>
            <Icon name="content_copy" size={14} />
            Ask the lead to plan this
          </button>
          <span className="lt-dim">Copies a prompt for the lead. The app does not write the plan.</span>
        </div>
      }
    >
      <div className="lt-dream-pane">
        <MarkdownRenderer content={dream.body || "_No readable rationale._"} className="lt-dream-body" />

        <section aria-label="Related artifacts">
          <div className="lt-dream-label">Related artifacts</div>
          {links.length === 0 ? (
            <div className="lt-dim lt-dream-none">None. A grounded dream names the file, milestone or task it comes from.</div>
          ) : (
            <ul className="lt-dream-links">
              {links.map((link) => (
                <li key={link.label}>
                  {link.kind === "text" ? (
                    <span className="lt-dream-link lt-dream-link--text">
                      <Icon name={LINK_ICON.text} size={12} />
                      {link.label}
                    </span>
                  ) : (
                    <button type="button" className={`lt-dream-link lt-dream-link--${link.kind}`} onClick={() => onFollow(link)} aria-label={`${link.label}. ${LINK_HINT[link.kind]}`}>
                      <Icon name={LINK_ICON[link.kind]} size={12} />
                      <span className="lt-mono">{link.label}</span>
                      <span className="lt-dream-link-hint">{LINK_HINT[link.kind]}</span>
                    </button>
                  )}
                </li>
              ))}
            </ul>
          )}
        </section>

        <dl className="lt-dream-prov">
          <dt>Context digest</dt>
          <dd>
            <code>{dream.context_digest || "unavailable"}</code>
          </dd>
          <dt>Captured</dt>
          <dd>{dream.created || "unknown"}</dd>
          <dt>Updated</dt>
          <dd>{dream.updated || "unknown"}</dd>
          <dt>Record</dt>
          <dd>
            <code>{dream.path}</code>
          </dd>
        </dl>
      </div>
    </DetailDrawer>
  );
}
