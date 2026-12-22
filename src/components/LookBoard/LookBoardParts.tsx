import { useState, type CSSProperties } from "react";
import { MarkdownRenderer } from "../../lib/markdown";
import { lookImageUrl } from "../../lib/lookImage";
import type { ApprovedShot, ArtDirection, LookChecklist, LookReference } from "../../types";
import { Card, Eyebrow, Pill } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { DetailDrawer, EmptyState } from "../Viz";
import {
  REFERENCE_STATUS_LABEL,
  REFERENCE_STATUS_PILL,
  currentVersion,
  defaultComparison,
  groupByScene,
  referenceStatus,
  safeColor,
  versionLabel,
} from "./model";

export function LookPicture({ path, alt, className = "" }: { path: string; alt: string; className?: string }) {
  return <img className={`lt-look-img ${className}`} src={lookImageUrl(path)} alt={alt} draggable={false} loading="lazy" />;
}

function FileHint({ path }: { path: string }) {
  return <code>{path}</code>;
}

// ─── Art direction ────────────────────────────────────────────────

export function ArtDirectionPart({ art }: { art: ArtDirection | null }) {
  if (!art) {
    return (
      <EmptyState
        illustration={<Icon name="palette" size={28} />}
        title="No art direction yet"
        hint={
          <>
            Add <FileHint path=".lmbrain-lite/look/ART-DIRECTION.md" /> with the target, the palette, the scale and axes, the materials, the camera bands and the things not to do. Ask the lead to write it with you.
          </>
        }
      />
    );
  }
  return (
    <div className="lt-look-art">
      {art.template && (
        <div className="lt-warnbox" role="note">
          <Icon name="warning" size={14} />
          <span>
            <FileHint path={art.path} /> is still the template of the kit. Ask the lead to fill it with the operator.
          </span>
        </div>
      )}
      {art.intro && <MarkdownRenderer className="lt-look-intro" content={art.intro} />}
      {art.palette.length > 0 && (
        <section className="lt-look-palette" aria-label="Palette">
          {art.palette.map((swatch, index) => {
            const color = safeColor(swatch.color);
            return (
              <div key={`${swatch.color}:${index}`} className="lt-look-swatch">
                <span className="lt-look-chip" style={color ? ({ "--swatch": color } as CSSProperties) : undefined} aria-hidden="true" />
                <span className="lt-look-swatch-text">
                  <strong>{swatch.name}</strong>
                  <code>{swatch.color}</code>
                  {swatch.note && <span className="lt-dim">{swatch.note}</span>}
                </span>
              </div>
            );
          })}
        </section>
      )}
      {art.sections.length === 0 ? (
        <EmptyState compact title="No sections" hint="Add a `## ` heading for each part of the art direction." />
      ) : (
        <div className="lt-look-sections lt-stagger">
          {art.sections.map((section, index) => (
            <Card key={`${section.title}:${index}`} className="lt-look-section" noTrace>
              <Eyebrow>{section.title}</Eyebrow>
              {section.body ? <MarkdownRenderer className="lt-look-md" content={section.body} /> : <p className="lt-dim">No text in this section.</p>}
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}

// ─── References ───────────────────────────────────────────────────

export function ReferencesEmpty() {
  return (
    <EmptyState
      illustration={<Icon name="visibility" size={28} />}
      title="No reference pictures yet"
      hint={
        <>
          Put the reference pictures in <FileHint path=".lmbrain-lite/look/references/" />. Record the note, the camera band, the scene and the source of each picture in <FileHint path="references.json" /> in the same folder.
        </>
      }
    />
  );
}

export function ReferenceTile({ reference, selected, onOpen }: { reference: LookReference; selected: boolean; onOpen: () => void }) {
  const status = referenceStatus(reference);
  return (
    <button
      type="button"
      className={["lt-look-tile", status === "obsolete" ? "is-obsolete" : "", selected ? "is-selected" : ""].filter(Boolean).join(" ")}
      aria-pressed={selected}
      aria-label={`Reference ${reference.file}: ${REFERENCE_STATUS_LABEL[status]}. Open the details`}
      onClick={onOpen}
    >
      <span className="lt-look-frame">
        {reference.exists ? <LookPicture path={reference.path} alt={`Reference ${reference.file}`} /> : <Icon name="warning" size={22} />}
      </span>
      <span className="lt-look-tile-body">
        <span className="lt-look-tile-head">
          <span className="lt-look-tile-name lt-mono">{reference.file}</span>
          <Pill kind={REFERENCE_STATUS_PILL[status]}>{REFERENCE_STATUS_LABEL[status]}</Pill>
        </span>
        {reference.note && <span className="lt-look-tile-note">{reference.note}</span>}
        <span className="lt-look-tags">
          {reference.band && <span className="lt-chip">band · {reference.band}</span>}
          {reference.scene && <span className="lt-chip lt-chip--mono">{reference.scene}</span>}
        </span>
      </span>
    </button>
  );
}

export function ReferenceDrawer({
  reference,
  busy,
  onClose,
  onMark,
}: {
  reference: LookReference;
  busy: boolean;
  onClose: () => void;
  onMark: (obsolete: boolean, reason: string | null) => void;
}) {
  const [reason, setReason] = useState("");
  const status = referenceStatus(reference);
  return (
    <DetailDrawer
      className="lt-look-drawer"
      title={reference.file}
      subtitle={REFERENCE_STATUS_LABEL[status]}
      ariaLabel="Reference details"
      onClose={onClose}
    >
      <div className="lt-look-drawer-body">
        {reference.exists ? <LookPicture path={reference.path} alt={`Reference ${reference.file}, large`} className="lt-look-img--large" /> : <p className="lt-warnbox">The record names a picture that is not in the folder.</p>}
        <dl className="lt-look-facts">
          <div>
            <dt>Note</dt>
            <dd>{reference.note ?? "—"}</dd>
          </div>
          <div>
            <dt>Camera band</dt>
            <dd>{reference.band ?? "—"}</dd>
          </div>
          <div>
            <dt>Scene</dt>
            <dd>{reference.scene ?? "—"}</dd>
          </div>
          <div>
            <dt>Source</dt>
            <dd>{reference.source ?? "—"}</dd>
          </div>
          <div>
            <dt>File</dt>
            <dd>
              <code>{reference.path}</code>
            </dd>
          </div>
        </dl>
        {reference.obsolete ? (
          <section className="lt-look-obsolete" aria-label="Obsolete reference">
            <p>
              <strong>Obsolete</strong> since {reference.obsolete.date || "an unknown date"} ({reference.obsolete.by}): {reference.obsolete.reason}
            </p>
            <p className="lt-dim">The agent sees this reference as not valid. A look review cannot use it.</p>
            <button type="button" className="lt-btn lt-btn--ghost" disabled={busy} onClick={() => onMark(false, null)}>
              Mark as valid again
            </button>
          </section>
        ) : (
          <form
            className="lt-look-obsolete"
            onSubmit={(event) => {
              event.preventDefault();
              if (reason.trim()) onMark(true, reason.trim());
            }}
          >
            <label htmlFor="look-obsolete-reason">Why is this reference not valid now?</label>
            <textarea id="look-obsolete-reason" className="lt-input" value={reason} placeholder="For example: the target changed to dusk light." onChange={(event) => setReason(event.target.value)} />
            <p className="lt-dim">The picture stays on the board. Only its record changes.</p>
            <button type="submit" className="lt-btn lt-btn--primary" disabled={busy || !reason.trim()}>
              Mark obsolete
            </button>
          </form>
        )}
      </div>
    </DetailDrawer>
  );
}

// ─── Approved looks ───────────────────────────────────────────────

export function ApprovedEmpty() {
  return (
    <EmptyState
      illustration={<Icon name="check_circle" size={28} />}
      title="No approved looks yet"
      hint={
        <>
          Approve the look of a milestone on the Visual review page. The app copies its captures to <FileHint path=".lmbrain-lite/look/approved/" />, and each shot appears here with its history.
        </>
      }
    />
  );
}

export function ApprovedGroups({ shots, selected, onOpen }: { shots: ApprovedShot[]; selected: string | null; onOpen: (shotId: string) => void }) {
  return (
    <div className="lt-look-groups">
      {groupByScene(shots).map((group) => (
        <section key={group.scene ?? "none"} aria-label={group.scene ? `Scene ${group.scene}` : "Shots without a scene"}>
          <Eyebrow>{group.scene ?? "No scene in shots.json"}</Eyebrow>
          <div className="lt-look-grid lt-stagger">
            {group.shots.map((shot) => {
              const current = currentVersion(shot);
              return (
                <button
                  key={shot.shot_id}
                  type="button"
                  className={["lt-look-tile", selected === shot.shot_id ? "is-selected" : ""].filter(Boolean).join(" ")}
                  aria-pressed={selected === shot.shot_id}
                  aria-label={`Shot ${shot.shot_id}: ${shot.versions.length} approved ${shot.versions.length === 1 ? "version" : "versions"}. Open the history`}
                  onClick={() => onOpen(shot.shot_id)}
                >
                  <span className="lt-look-frame">{current && <LookPicture path={current.path} alt={`Approved look ${shot.shot_id}`} />}</span>
                  <span className="lt-look-tile-body">
                    <span className="lt-look-tile-head">
                      <span className="lt-look-tile-name lt-mono">{shot.shot_id}</span>
                      <span className="lt-chip">{shot.versions.length} {shot.versions.length === 1 ? "version" : "versions"}</span>
                    </span>
                    {current && <span className="lt-look-tile-note">{versionLabel(current)}</span>}
                    {shot.band && (
                      <span className="lt-look-tags">
                        <span className="lt-chip">band · {shot.band}</span>
                      </span>
                    )}
                  </span>
                </button>
              );
            })}
          </div>
        </section>
      ))}
    </div>
  );
}

function CompareSlider({ shot }: { shot: ApprovedShot }) {
  const [initialBefore, initialAfter] = defaultComparison(shot);
  const [before, setBefore] = useState(initialBefore);
  const [after, setAfter] = useState(initialAfter);
  const [split, setSplit] = useState(50);
  const left = shot.versions[before];
  const right = shot.versions[after];
  if (!left || !right) return null;
  const option = (index: number) => (
    <option key={index} value={index}>
      {index + 1}. {versionLabel(shot.versions[index]!)}
    </option>
  );
  return (
    <div className="lt-look-compare">
      <div className="lt-look-compare-pick">
        <label>
          Before
          <select className="lt-input" value={before} onChange={(event) => setBefore(Number(event.target.value))}>
            {shot.versions.map((_, index) => option(index))}
          </select>
        </label>
        <label>
          After
          <select className="lt-input" value={after} onChange={(event) => setAfter(Number(event.target.value))}>
            {shot.versions.map((_, index) => option(index))}
          </select>
        </label>
      </div>
      <div className="lt-look-slider">
        <LookPicture path={right.path} alt={`After: ${versionLabel(right)}`} />
        <div className="lt-look-slider-top" style={{ clipPath: `inset(0 ${100 - split}% 0 0)` }}>
          <LookPicture path={left.path} alt={`Before: ${versionLabel(left)}`} />
        </div>
      </div>
      <input type="range" min="0" max="100" value={split} aria-label="Before and after split" onChange={(event) => setSplit(Number(event.target.value))} />
    </div>
  );
}

export function ShotDrawer({ shot, onClose }: { shot: ApprovedShot; onClose: () => void }) {
  return (
    <DetailDrawer
      className="lt-look-drawer"
      title={shot.shot_id}
      subtitle={[shot.scene, shot.band ? `band ${shot.band}` : null, `${shot.versions.length} approved`].filter(Boolean).join(" · ")}
      ariaLabel="Shot history"
      onClose={onClose}
      tabs={[
        {
          id: "history",
          label: `History · ${shot.versions.length}`,
          content: (
            <ol className="lt-look-history" aria-label={`Approved versions of ${shot.shot_id}, oldest first`}>
              {shot.versions.map((version, index) => (
                <li key={version.path} className={index === shot.versions.length - 1 ? "is-current" : undefined}>
                  <LookPicture path={version.path} alt={`Version ${index + 1} of ${shot.shot_id}`} />
                  <span>
                    <strong>
                      {index + 1}. {version.milestone_id ?? "No milestone"}
                    </strong>
                    {version.milestone_title && <span className="lt-dim"> · {version.milestone_title}</span>}
                    <br />
                    <span className="lt-dim">{version.approved ? `approved ${version.approved}` : "approval date not known"}</span>
                    {version.review_id && <span className="lt-mono lt-dim"> · {version.review_id}</span>}
                    {index === shot.versions.length - 1 && (
                      <>
                        {" "}
                        <Pill kind="done">baseline</Pill>
                      </>
                    )}
                  </span>
                </li>
              ))}
            </ol>
          ),
        },
        {
          id: "compare",
          label: "Compare",
          content:
            shot.versions.length < 2 ? (
              <EmptyState compact title="One version only" hint="The compare mode needs two approved versions of the shot." />
            ) : (
              <CompareSlider shot={shot} />
            ),
        },
      ]}
    />
  );
}

// ─── Checklist ────────────────────────────────────────────────────

export function ChecklistPart({ checklist }: { checklist: LookChecklist | null }) {
  if (!checklist || checklist.groups.length === 0) {
    return (
      <EmptyState
        illustration={<Icon name="check_circle" size={28} />}
        title="No defect checklist yet"
        hint={
          <>
            Add <FileHint path=".lmbrain-lite/look/checklist.md" /> with a <code>## </code> heading for each group and one list item for each defect class. Write the kind and the source after a learned class, for example <code>(look). Source: M-12.</code>
          </>
        }
      />
    );
  }
  return (
    <div className="lt-look-checklist lt-stagger">
      {checklist.groups.map((group, index) => (
        <Card key={`${group.title}:${index}`} className="lt-look-section" noTrace accent={group.learned}>
          <div className="lt-look-group-head">
            <Eyebrow>{group.title}</Eyebrow>
            {group.learned && <Pill kind="approved">learned by the project</Pill>}
          </div>
          {group.classes.length === 0 ? (
            <p className="lt-dim">No class in this group yet.</p>
          ) : (
            <ul className="lt-look-classes">
              {group.classes.map((item, itemIndex) => (
                <li key={`${item.name}:${itemIndex}`}>
                  <span>{item.name}</span>
                  {item.source && <span className="lt-chip lt-chip--mono">source · {item.source}</span>}
                </li>
              ))}
            </ul>
          )}
        </Card>
      ))}
    </div>
  );
}
