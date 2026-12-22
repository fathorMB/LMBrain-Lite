import { useCallback, useEffect, useMemo, useRef, useState, type MouseEvent } from "react";
import { addLookAnnotation, approveLook, getVisualReviews, requestLookChanges } from "../../lib/commands";
import { lookImageUrl, lookMediaType } from "../../lib/lookImage";
import type { LookReview, VisualReviewData } from "../../types";
import { useWorkspace } from "../../hooks/useWorkspace";
import { ChipFilter, EmptyState, Skeleton } from "../Viz";
import { Icon } from "../Shared/Icon";
import { takeVisualReviewTarget } from "./target";
import "./visualReview.css";

type CompareMode = "side" | "slider" | "loupe";

function Picture({ path, alt, className = "" }: { path: string; alt: string; className?: string }) {
  const [failed, setFailed] = useState<string | null>(null);
  // An old record can name a file that is gone, in a different folder or in a different format.
  if (failed === path) return <span className="lt-vr-missing">The app cannot show {path}.</span>;
  return <img className={`lt-vr-image ${className}`} src={lookImageUrl(path)} alt={alt} draggable={false} onError={() => setFailed(path)} />;
}

/** A picture, or a player for a sound or a video (#114). The files have no captions: the critic record is their text. */
function Evidence({ path, alt }: { path: string; alt: string }) {
  const type = lookMediaType(path);
  if (type === "image") return <Picture path={path} alt={alt} />;
  const src = lookImageUrl(path);
  return type === "sound" ? (
    // eslint-disable-next-line jsx-a11y/media-has-caption
    <audio className="lt-vr-sound" controls preload="metadata" src={src} aria-label={alt} />
  ) : (
    // eslint-disable-next-line jsx-a11y/media-has-caption
    <video className="lt-vr-image" controls preload="metadata" src={src} aria-label={alt} />
  );
}

const CAPTION_NOUN = { image: "capture", sound: "sound", video: "video" } as const;

/** The word for a file in its caption. One shot can change from a video to a picture. */
function noun(path: string): string {
  return CAPTION_NOUN[lookMediaType(path)];
}

function previousApprovedPath(data: Pick<VisualReviewData, "milestones" | "approved">, milestoneId: string, shotId: string): string | null {
  const current = data.milestones.find((item) => item.id === milestoneId);
  if (!current) return null;
  const candidate = Object.entries(data.approved)
    .filter(([id, shots]) => {
      const milestone = data.milestones.find((item) => item.id === id);
      return shots?.[shotId] && milestone && (milestone.priority < current.priority || (milestone.priority === current.priority && id < milestoneId));
    })
    .sort(([leftId], [rightId]) => {
      const left = data.milestones.find((item) => item.id === leftId)!;
      const right = data.milestones.find((item) => item.id === rightId)!;
      return right.priority - left.priority || rightId.localeCompare(leftId);
    })[0];
  return candidate?.[1]?.[shotId] ?? null;
}

/** The milestone that the page opens first: one in review that has a record, then the newest record (#113). */
function firstMilestone(data: VisualReviewData): string {
  const recorded = new Set(data.reviews.map((review) => review.milestone_id));
  return data.milestones.find((item) => item.status === "review" && recorded.has(item.id))?.id ?? data.reviews[0]?.milestone_id ?? "";
}

export function VisualReviewView() {
  const { state, showToast, refreshWorkspaceData } = useWorkspace();
  const [reviews, setReviews] = useState<LookReview[] | null>(null);
  const [milestones, setMilestones] = useState<VisualReviewData["milestones"]>([]);
  const [approved, setApproved] = useState<VisualReviewData["approved"]>({});
  const [milestoneId, setMilestoneId] = useState(() => takeVisualReviewTarget() ?? "");
  const [reviewId, setReviewId] = useState("");
  const [shotId, setShotId] = useState("");
  const [mode, setMode] = useState<CompareMode>("side");
  const [split, setSplit] = useState(50);
  const [draft, setDraft] = useState<{ x: number; y: number } | null>(null);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const profile = state.currentWorkspace?.profile;
  const noteRef = useRef<HTMLTextAreaElement>(null);

  const load = useCallback(async () => {
    try {
      const data = await getVisualReviews();
      setReviews(data.reviews);
      setMilestones(data.milestones);
      setApproved(data.approved);
      setError(null);
      setMilestoneId((current) => current || firstMilestone(data));
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
      setReviews([]);
    }
  }, []);

  useEffect(() => {
    if (profile !== "gamedev") return;
    let alive = true;
    getVisualReviews()
      .then((data) => {
        if (!alive) return;
        setReviews(data.reviews);
        setMilestones(data.milestones);
        setApproved(data.approved);
        setError(null);
        setMilestoneId((current) => current || firstMilestone(data));
      })
      .catch((reason: unknown) => {
        if (!alive) return;
        setError(reason instanceof Error ? reason.message : String(reason));
        setReviews([]);
      });
    return () => {
      alive = false;
    };
  }, [profile]);

  const milestoneReviews = useMemo(() => (reviews ?? []).filter((review) => review.milestone_id === milestoneId), [reviews, milestoneId]);
  const review = milestoneReviews.find((item) => item.review_id === reviewId) ?? milestoneReviews[0] ?? null;
  const shot = review?.shots.find((item) => item.id === shotId) ?? review?.shots[0] ?? null;
  const milestone = milestones.find((item) => item.id === milestoneId);
  const reference = shot?.reference ?? (review?.references.length === 1 ? review.references[0] : null);
  const previous = review && shot
    ? (reviews ?? []).find((item) => item.milestone_id === review.milestone_id && item.created < review.created && item.shots.some((candidate) => candidate.id === shot.id))?.shots.find((candidate) => candidate.id === shot.id)?.path ?? null
    : null;
  const approvedPath = milestoneId && shot ? previousApprovedPath({ milestones, approved }, milestoneId, shot.id) : null;
  const media = shot ? lookMediaType(shot.path) : "image";
  // The slider lays one picture on the other: a reference of a different type cannot be there.
  const referencePicture = reference && lookMediaType(reference) === "image" ? reference : null;
  const annotations = review?.annotations.filter((item) => item.shot_id === shot?.id) ?? [];

  useEffect(() => {
    if (draft) noteRef.current?.focus();
  }, [draft]);

  if (state.currentWorkspace?.profile !== "gamedev") return null;

  const selectMilestone = (id: string) => {
    setMilestoneId(id);
    setReviewId("");
    setShotId("");
    setDraft(null);
    setNote("");
  };

  const pin = (event: MouseEvent<HTMLButtonElement>) => {
    if (!shot) return;
    const bounds = event.currentTarget.getBoundingClientRect();
    setDraft(event.detail === 0 && event.clientX === 0 && event.clientY === 0 ? { x: 500, y: 500 } : {
      x: Math.max(0, Math.min(1000, Math.round(((event.clientX - bounds.left) / bounds.width) * 1000))),
      y: Math.max(0, Math.min(1000, Math.round(((event.clientY - bounds.top) / bounds.height) * 1000))),
    });
  };

  const saveNote = async () => {
    if (!review || !shot || !draft || !note.trim()) return;
    setBusy(true);
    try {
      await addLookAnnotation(review.review_id, shot.id, draft.x, draft.y, note.trim());
      setDraft(null);
      setNote("");
      await load();
      showToast("Annotation saved with the review.");
    } catch (reason) {
      showToast(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const verdict = async (accept: boolean) => {
    if (!milestoneId) return;
    setBusy(true);
    try {
      if (accept) await approveLook(milestoneId);
      else await requestLookChanges(milestoneId);
      showToast(accept ? "Look approved. Captures moved to the approved folder." : "Changes requested. Each annotation is now a task.");
      await Promise.all([load(), refreshWorkspaceData()]);
    } catch (reason) {
      showToast(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="lt-vr">
      <header className="lt-vr-head">
        <p className="lt-dim">Compare each capture with its reference and record the operator decision.</p>
        {milestone?.status === "review" && (
          <div className="lt-vr-verdict" role="group" aria-label="Operator verdict">
            <button type="button" className="lt-btn lt-btn--ghost" disabled={busy} onClick={() => void verdict(false)}>Request changes</button>
            <button type="button" className="lt-btn lt-btn--primary" disabled={busy} onClick={() => void verdict(true)}>Approve the look</button>
          </div>
        )}
      </header>

      <div className="lt-vr-filters">
        <label>Milestone
          <select className="lt-input" value={milestoneId} onChange={(event) => selectMilestone(event.target.value)}>
            {milestones.filter((item) => (reviews ?? []).some((review) => review.milestone_id === item.id)).map((item) => <option key={item.id} value={item.id}>{item.id} · {item.title} · {item.status}</option>)}
          </select>
        </label>
        <label>Review
          <select className="lt-input" value={review?.review_id ?? ""} onChange={(event) => { setReviewId(event.target.value); setShotId(""); setDraft(null); setNote(""); }}>
            {milestoneReviews.map((item) => <option key={item.review_id} value={item.review_id}>{item.review_id} · {item.task_id}</option>)}
          </select>
        </label>
        <label>Shot
          <select className="lt-input" value={shot?.id ?? ""} onChange={(event) => { setShotId(event.target.value); setDraft(null); setNote(""); }}>
            {review?.shots.map((item) => <option key={item.id} value={item.id}>{item.id}</option>)}
          </select>
        </label>
        {media === "image" && <ChipFilter className="lt-vr-modes" label="Compare mode" hideLabel value={mode} onChange={(value) => setMode(value as CompareMode)} options={[{ value: "side", label: "Side by side" }, { value: "slider", label: "Slider" }, { value: "loupe", label: "Native loupe" }]} />}
      </div>

      {error ? <div className="lt-critbox" role="alert">{error}</div> : reviews === null ? <Skeleton variant="block" height={340} label="Loading visual reviews" /> : !review || !shot ? (
        <EmptyState illustration={<Icon name="visibility" size={30} />} title="No visual reviews yet" hint="The lead records a review with lite_look_review. Its captures, references and critic record appear here. Give the verdict of a milestone without a visual review on the Roadmap." />
      ) : (
        <>
          <section className={`lt-vr-stage${media === "sound" ? " lt-vr-stage--sound" : ""}`} aria-label={`Capture ${shot.id}`}>
            {media !== "image" ? (
              <div className="lt-vr-grid">
                <figure>
                  <figcaption>Current {media}</figcaption>
                  <Evidence path={shot.path} alt={`Current ${media} ${shot.id}`} />
                  <button type="button" className="lt-btn lt-btn--ghost lt-vr-add-note" onClick={() => setDraft({ x: 500, y: 500 })}>
                    Add a note
                  </button>
                </figure>
                {reference && <figure><figcaption>Reference</figcaption><Evidence path={reference} alt={`Reference for ${shot.id}`} /></figure>}
                {previous && <figure><figcaption>Previous {noun(previous)}</figcaption><Evidence path={previous} alt={`Previous ${noun(previous)} ${shot.id}`} /></figure>}
                {approvedPath && <figure><figcaption>Approved {noun(approvedPath)}</figcaption><Evidence path={approvedPath} alt={`Approved ${noun(approvedPath)} ${shot.id}`} /></figure>}
              </div>
            ) : mode === "side" ? (
              <div className="lt-vr-grid">
                <figure><figcaption>Current capture</figcaption><CaptureWithPins path={shot.path} alt={`Current capture ${shot.id}`} annotations={annotations} onPin={pin} draft={draft} /></figure>
                <figure><figcaption>Reference</figcaption>{reference ? <Evidence path={reference} alt={`Reference for ${shot.id}`} /> : <span>No reference</span>}</figure>
                <figure><figcaption>Previous {previous ? noun(previous) : "capture"}</figcaption>{previous ? <Evidence path={previous} alt={`Previous ${noun(previous)} ${shot.id}`} /> : <span>No previous capture</span>}</figure>
                <figure><figcaption>Approved look</figcaption>{approvedPath ? <Evidence path={approvedPath} alt={`Approved look ${shot.id}`} /> : <span>No approved capture</span>}</figure>
              </div>
            ) : mode === "slider" ? (
              <div className="lt-vr-slider">
                <Picture path={referencePicture ?? shot.path} alt={`Reference for ${shot.id}`} />
                <div className="lt-vr-slider-top" style={{ clipPath: `inset(0 ${100 - split}% 0 0)` }}><Picture path={shot.path} alt={`Current capture ${shot.id}`} /></div>
                <input type="range" min="0" max="100" value={split} aria-label="Capture and reference split" onChange={(event) => setSplit(Number(event.target.value))} />
              </div>
            ) : (
              <>
                {/* The scroll region needs keyboard focus for native-resolution inspection. */}
                {/* eslint-disable-next-line jsx-a11y/no-noninteractive-tabindex */}
                <div className="lt-vr-loupe" role="region" tabIndex={0} aria-label="Native resolution capture. Scroll to inspect it."><Picture path={shot.path} alt={`Native resolution capture ${shot.id}`} /></div>
              </>
            )}
          </section>

          <div className="lt-vr-details">
            <section className="lt-vr-panel">
              <h2>Operator annotations</h2>
              <p>{media === "image" ? "Select the current capture to place a pin." : `Add a note about the ${media}. Write the time if it is important.`} Request changes turns every note into a task.</p>
              {draft && <form onSubmit={(event) => { event.preventDefault(); void saveNote(); }} className="lt-vr-note-form">
                <label htmlFor="look-note">{media === "image" ? `Note at ${(draft.x / 10).toFixed(1)}%, ${(draft.y / 10).toFixed(1)}%` : `Note on ${shot.id}`}</label>
                <textarea ref={noteRef} id="look-note" value={note} onChange={(event) => setNote(event.target.value)} placeholder="Describe the change" />
                <div><button type="submit" className="lt-btn lt-btn--primary" disabled={busy || !note.trim()}>Save annotation</button><button type="button" className="lt-btn lt-btn--ghost" onClick={() => setDraft(null)}>Cancel</button></div>
              </form>}
              {annotations.length === 0 ? <p className="lt-dim">No annotations on this shot.</p> : <ul className="lt-vr-notes">{annotations.map((item) => <li key={item.id}><strong>{item.id}</strong><span>{item.note}</span>{media === "image" && <small>{(item.x / 10).toFixed(1)}%, {(item.y / 10).toFixed(1)}%</small>}</li>)}</ul>}
            </section>
            <section className="lt-vr-panel">
              <h2>Critic record</h2>
              <p><strong>{review.critic_verdict}</strong></p>
              <dl>{Object.entries(review.checklist).map(([name, result]) => <div key={name}><dt>{name}</dt><dd>{result}</dd></div>)}</dl>
              <h3>Defects and triage</h3>
              {review.defects.length ? <ul>{review.defects.map((defect, index) => <li key={index}>{defect.description} — {defect.triage}</li>)}</ul> : <p>No defects recorded.</p>}
              <h3>Motion</h3><p>{review.motion}</p>
              <h3>Not verified</h3>{review.not_verified.length ? <ul>{review.not_verified.map((item) => <li key={item}>{item}</li>)}</ul> : <p>No unverified items.</p>}
            </section>
          </div>
        </>
      )}
    </div>
  );
}

function CaptureWithPins({ path, alt, annotations, draft, onPin }: { path: string; alt: string; annotations: LookReview["annotations"]; draft: { x: number; y: number } | null; onPin: (event: MouseEvent<HTMLButtonElement>) => void }) {
  return <div className="lt-vr-capture">
    <button type="button" className="lt-vr-pin-target" aria-label="Place an annotation pin on the current capture" onClick={onPin}><Picture path={path} alt={alt} /></button>
    {annotations.map((item) => <span key={item.id} className="lt-vr-pin" style={{ left: `${item.x / 10}%`, top: `${item.y / 10}%` }} title={item.note}>{item.id}</span>)}
    {draft && <span className="lt-vr-pin lt-vr-pin--draft" style={{ left: `${draft.x / 10}%`, top: `${draft.y / 10}%` }}>+</span>}
  </div>;
}
