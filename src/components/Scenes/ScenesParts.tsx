import { useEffect, useRef } from "react";
import { relativeTime } from "../../lib/logTime";
import { lookImageUrl } from "../../lib/lookImage";
import type { SceneEntry, SceneMarker, SceneRun } from "../../types";
import { Card, Eyebrow, Pill } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { Modal } from "../Shared/Modal";
import { DetailDrawer, EmptyState } from "../Viz";
import { RUN_LABEL, RUN_PILL, runState, runSummary, shortName } from "./model";

export function ScenesEmpty({ fileFound }: { fileFound: boolean }) {
  return (
    <EmptyState
      illustration={<Icon name="scenes" size={28} />}
      title={fileFound ? "No scenes in scenes.md" : "No scenes.md yet"}
      hint={
        <>
          {fileFound ? "The file has no table row." : <>Add <code>.lmbrain-lite/scenes.md</code>.</>} Write one row for each scene or lab: <code>| Scene | Purpose | Launch command |</code>. The Launch button runs only the command of that row.
        </>
      }
    />
  );
}

export function MarkerBanner({ marker, stale }: { marker: SceneMarker | null; stale: boolean }) {
  if (!marker) {
    return (
      <div className="lt-scenes-marker is-unset">
        <Icon name="star" size={15} />
        <span>
          No state-of-the-art scene yet. The lead sets it with <code>lite_scene_mark</code>.
        </span>
      </div>
    );
  }
  return (
    <Card className="lt-scenes-marker" accent noTrace>
      <Icon name="star" size={16} />
      <div>
        <Eyebrow>State of the art</Eyebrow>
        <div className="lt-scenes-marker-name">{marker.scene}</div>
        <p>{marker.reason}</p>
        <span className="lt-dim">
          Set by {marker.by} on {marker.date}
          {marker.milestone_id ? ` · ${marker.milestone_id}` : ""}
        </span>
        {stale && (
          <p className="lt-warnbox" role="note">
            This scene is not a row of scenes.md now. Ask the lead to set the marker again.
          </p>
        )}
      </div>
    </Card>
  );
}

export function SceneCard({
  scene,
  run,
  selected,
  busy,
  onOpen,
  onLaunch,
  onOpenReview,
}: {
  scene: SceneEntry;
  run: SceneRun | null;
  selected: boolean;
  busy: boolean;
  onOpen: () => void;
  onLaunch: () => void;
  onOpenReview: () => void;
}) {
  const latest = scene.captures[0];
  return (
    <article className={["lt-scene", scene.state_of_the_art ? "is-marked" : "", selected ? "is-selected" : ""].filter(Boolean).join(" ")} aria-label={`Scene ${scene.name}`}>
      <button type="button" className="lt-scene-open" aria-pressed={selected} aria-label={`${shortName(scene.name)}: open the details`} onClick={onOpen}>
        <span className="lt-scene-frame">{latest ? <img className="lt-scene-img" src={lookImageUrl(latest.path)} alt={`Last capture of ${scene.name}`} draggable={false} loading="lazy" /> : <Icon name="scenes" size={24} />}</span>
        <span className="lt-scene-body">
          <span className="lt-scene-head">
            <span className="lt-scene-name">{shortName(scene.name)}</span>
            {scene.state_of_the_art && (
              <Pill kind="approved">
                <Icon name="star" size={11} /> state of the art
              </Pill>
            )}
            {run && <Pill kind={RUN_PILL[runState(run)]}>{RUN_LABEL[runState(run)]}</Pill>}
          </span>
          <span className="lt-scene-path lt-mono">{scene.name}</span>
          <span className="lt-scene-purpose">{scene.purpose || "No purpose in scenes.md."}</span>
          <span className="lt-scene-meta">
            <span>
              <Icon name="history" size={11} /> {scene.last_capture ? `captured ${relativeTime(scene.last_capture)}` : "no capture yet"}
            </span>
            <span>
              {scene.shots.length} {scene.shots.length === 1 ? "shot" : "shots"}
            </span>
            {scene.milestones.length > 0 && <span className="lt-mono">{scene.milestones.join(" · ")}</span>}
          </span>
        </span>
      </button>
      <footer className="lt-scene-actions">
        {scene.command ? (
          <button type="button" className="lt-btn lt-btn--primary" disabled={busy} onClick={onLaunch} title={scene.command}>
            <Icon name="play" size={13} /> Launch
          </button>
        ) : (
          <span className="lt-dim lt-scene-nocmd">No launch command in scenes.md</span>
        )}
        {scene.captures.length > 0 && (
          <button type="button" className="lt-btn lt-btn--ghost" onClick={onOpenReview}>
            <Icon name="visibility" size={13} /> Visual review
          </button>
        )}
      </footer>
    </article>
  );
}

function RunOutput({ run, onStop }: { run: SceneRun; onStop: () => void }) {
  const ref = useRef<HTMLPreElement>(null);
  useEffect(() => {
    const node = ref.current;
    if (node) node.scrollTop = node.scrollHeight;
  }, [run.output]);
  const state = runState(run);
  return (
    <section className="lt-scene-run" aria-label="Launch output">
      <header>
        <Pill kind={RUN_PILL[state]}>{RUN_LABEL[state]}</Pill>
        <span className="lt-dim">
          {runSummary(run)} · started {relativeTime(run.started)}
        </span>
        {run.running && (
          <button type="button" className="lt-btn lt-btn--ghost" onClick={onStop}>
            Stop
          </button>
        )}
      </header>
      <code className="lt-scene-cmd">{run.command}</code>
      {/* The output region scrolls; keyboard users need focus to read it. */}
      {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
      <pre ref={ref} className="lt-scene-output" tabIndex={0} aria-live="polite" aria-label={`Output of ${run.scene}`}>
        {run.output || "No output yet."}
      </pre>
    </section>
  );
}

export function SceneDrawer({
  scene,
  run,
  tab,
  onTab,
  onClose,
  onStop,
  onOpenReview,
}: {
  scene: SceneEntry;
  run: SceneRun | null;
  tab: string;
  onTab: (id: string) => void;
  onClose: () => void;
  onStop: (id: number) => void;
  onOpenReview: () => void;
}) {
  return (
    <DetailDrawer
      className="lt-scenes-drawer"
      title={shortName(scene.name)}
      subtitle={scene.name}
      ariaLabel="Scene details"
      onClose={onClose}
      activeTab={tab}
      onTabChange={onTab}
      tabs={[
        {
          id: "captures",
          label: `Captures · ${scene.captures.length}`,
          content:
            scene.captures.length === 0 ? (
              <EmptyState compact title="No capture yet" hint="A look review with a shot of this scene adds its captures here. Define the shots in look/shots.json." />
            ) : (
              <div className="lt-scene-captures">
                {scene.captures.map((capture) => (
                  <figure key={`${capture.review_id}:${capture.shot_id}:${capture.path}`}>
                    <img className="lt-scene-img" src={lookImageUrl(capture.path)} alt={`Capture ${capture.shot_id} of ${capture.review_id}`} draggable={false} loading="lazy" />
                    <figcaption>
                      <span className="lt-mono">{capture.shot_id}</span>
                      <span className="lt-dim">
                        {capture.milestone_id} · {capture.review_id} · {relativeTime(capture.created)}
                      </span>
                    </figcaption>
                  </figure>
                ))}
                <button type="button" className="lt-btn lt-btn--ghost" onClick={onOpenReview}>
                  <Icon name="visibility" size={13} /> Open the Visual review page
                </button>
              </div>
            ),
        },
        {
          id: "shots",
          label: `Shots · ${scene.shots.length}`,
          content:
            scene.shots.length === 0 ? (
              <EmptyState compact title="No shot for this scene" hint="Add a shot with this scene to look/shots.json." />
            ) : (
              <ul className="lt-scene-shots">
                {scene.shots.map((shot) => (
                  <li key={shot.id}>
                    <span className="lt-mono">{shot.id}</span>
                    {shot.band && <span className="lt-chip">band · {shot.band}</span>}
                    {shot.camera_pose && <span className="lt-chip lt-chip--mono">{shot.camera_pose}</span>}
                  </li>
                ))}
              </ul>
            ),
        },
        {
          id: "output",
          label: run ? `Output · ${RUN_LABEL[runState(run)]}` : "Output",
          content: run ? (
            <RunOutput run={run} onStop={() => onStop(run.id)} />
          ) : (
            <EmptyState compact title="Not launched from the app" hint={scene.command ? <>Launch runs <code>{scene.command}</code> in the project folder and shows its output here.</> : "The row has no launch command."} />
          ),
        },
        {
          id: "facts",
          label: "Facts",
          content: (
            <dl className="lt-scene-facts">
              <div>
                <dt>Purpose</dt>
                <dd>{scene.purpose || "—"}</dd>
              </div>
              <div>
                <dt>Launch</dt>
                <dd>{scene.command ? <code>{scene.command}</code> : "No command"}</dd>
              </div>
              <div>
                <dt>Milestones</dt>
                <dd>{scene.milestones.length > 0 ? scene.milestones.map((id) => <span key={id} className="lt-chip lt-chip--mono">{id}</span>) : "—"}</dd>
              </div>
              <div>
                <dt>Last capture</dt>
                <dd>{scene.last_capture ?? "—"}</dd>
              </div>
            </dl>
          ),
        },
      ]}
    />
  );
}

export function SecondInstanceDialog({ scene, warnings, onCancel, onConfirm }: { scene: string; warnings: string[]; onCancel: () => void; onConfirm: () => void }) {
  return (
    <Modal isOpen onClose={onCancel} title="Start a second instance?" subtitle={shortName(scene)} maxWidth="min(520px, 95vw)">
      <div className="lt-scenes-confirm">
        <div className="lt-warnbox" role="alert">
          <Icon name="warning" size={14} />
          <ul>
            {warnings.map((warning) => (
              <li key={warning}>{warning}</li>
            ))}
          </ul>
        </div>
        <p className="lt-dim">Two instances can lock the same project files. Close the open editor or game first, or start the scene again.</p>
        <div className="lt-scenes-confirm-actions">
          <button type="button" className="lt-btn lt-btn--ghost" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="lt-btn lt-btn--primary" onClick={onConfirm}>
            Start a second instance
          </button>
        </div>
      </div>
    </Modal>
  );
}
