import "./LookBoardView.css";
import { useCallback, useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getLookBoard, setLookReferenceObsolete } from "../../lib/commands";
import type { LookBoardData } from "../../types";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile, Skeleton } from "../Viz";
import {
  ApprovedEmpty,
  ApprovedGroups,
  ArtDirectionPart,
  ChecklistPart,
  ReferenceDrawer,
  ReferenceTile,
  ReferencesEmpty,
  ShotDrawer,
} from "./LookBoardParts";
import {
  PARTS,
  REFERENCE_STATUS_LABEL,
  classCount,
  countReferences,
  learnedCount,
  matchesReference,
  partCount,
  type BoardPart,
  type ReferenceStatus,
} from "./model";

const STATUS_ORDER: ReferenceStatus[] = ["valid", "obsolete", "unrecorded", "missing"];

function message(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

/** Look board (#79): the visual source of truth of a gamedev project, from `.lmbrain-lite/look/`. */
export function LookBoardView() {
  const { state, showToast } = useWorkspace();
  const gamedev = state.currentWorkspace?.profile === "gamedev";
  const [board, setBoard] = useState<LookBoardData | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [part, setPart] = useState<BoardPart>("art");
  const [referenceFilter, setReferenceFilter] = useState(CHIP_ALL);
  const [selectedReference, setSelectedReference] = useState<string | null>(null);
  const [selectedShot, setSelectedShot] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      setBoard(await getLookBoard());
      setError(null);
    } catch (reason) {
      setError(message(reason));
    }
  }, []);

  useEffect(() => {
    if (!gamedev) return;
    let alive = true;
    getLookBoard()
      .then((data) => {
        if (!alive) return;
        setBoard(data);
        setError(null);
      })
      .catch((reason: unknown) => {
        if (alive) setError(message(reason));
      });
    return () => {
      alive = false;
    };
  }, [gamedev]);

  if (!gamedev) return null;

  const choosePart = (value: string) => {
    setPart(value as BoardPart);
    setSelectedReference(null);
    setSelectedShot(null);
  };

  const mark = async (file: string, obsolete: boolean, reason: string | null) => {
    setBusy(true);
    try {
      await setLookReferenceObsolete(file, obsolete, reason);
      await load();
      showToast(obsolete ? "Reference marked obsolete. The agent sees it as not valid." : "Reference marked as valid again.");
    } catch (reason) {
      showToast(message(reason));
    } finally {
      setBusy(false);
    }
  };

  const reference = board?.references.find((item) => item.file === selectedReference) ?? null;
  const shot = board?.approved.find((item) => item.shot_id === selectedShot) ?? null;
  const counts = board ? countReferences(board.references) : new Map<ReferenceStatus, number>();
  const shownReferences = board?.references.filter((item) => matchesReference(item, referenceFilter)) ?? [];

  return (
    <div className="lt-look">
      <div className="lt-look-main">
        <header className="lt-look-head">
          <Icon name="palette" size={14} />
          <span>
            The visual source of truth of the project, from <code>.lmbrain-lite/look/</code>. You can mark a reference as obsolete: the agent then sees it as not valid.
          </span>
        </header>

        {error ? (
          <div className="lt-critbox" role="alert">
            {error}
          </div>
        ) : board === null ? (
          <Skeleton variant="block" height={320} label="Loading the look board" />
        ) : (
          <>
            <div className="lt-look-kpis">
              <KpiTile label="Palette colours" value={board.art_direction?.palette.length ?? 0} hint={board.art_direction ? `${board.art_direction.sections.length} sections` : "no art direction"} />
              <KpiTile label="References" value={board.references.length} color="var(--violet)" hint={`${counts.get("obsolete") ?? 0} obsolete`} />
              <KpiTile label="Approved shots" value={board.approved.length} color="var(--good)" hint={`${board.approved.reduce((total, item) => total + item.versions.length, 0)} versions`} />
              <KpiTile label="Defect classes" value={classCount(board.checklist)} color="var(--warn)" hint={`${learnedCount(board.checklist)} learned by the project`} />
            </div>

            <ChipFilter label="Part" hideLabel value={part} onChange={choosePart} options={PARTS.map((item) => ({ value: item.value, label: item.label, count: partCount(board, item.value) }))} />

            {part === "art" && <ArtDirectionPart art={board.art_direction} />}

            {part === "references" &&
              (board.references.length === 0 ? (
                <ReferencesEmpty />
              ) : (
                <>
                  <ChipFilter
                    label="Status"
                    value={referenceFilter}
                    onChange={setReferenceFilter}
                    allLabel="All"
                    allCount={board.references.length}
                    options={STATUS_ORDER.filter((status) => counts.has(status)).map((status) => ({ value: status, label: REFERENCE_STATUS_LABEL[status], count: counts.get(status) }))}
                  />
                  {shownReferences.length === 0 ? (
                    <EmptyState compact title="No references match" hint="Clear the status chip." />
                  ) : (
                    <div className="lt-look-grid lt-stagger" aria-label={`${shownReferences.length} references`}>
                      {shownReferences.map((item) => (
                        <ReferenceTile key={item.file} reference={item} selected={item.file === selectedReference} onOpen={() => setSelectedReference((current) => (current === item.file ? null : item.file))} />
                      ))}
                    </div>
                  )}
                </>
              ))}

            {part === "approved" &&
              (board.approved.length === 0 ? (
                <ApprovedEmpty />
              ) : (
                <ApprovedGroups shots={board.approved} selected={selectedShot} onOpen={(id) => setSelectedShot((current) => (current === id ? null : id))} />
              ))}

            {part === "checklist" && <ChecklistPart checklist={board.checklist} />}
          </>
        )}
      </div>
      {part === "references" && reference && (
        <ReferenceDrawer key={reference.file} reference={reference} busy={busy} onClose={() => setSelectedReference(null)} onMark={(obsolete, reason) => void mark(reference.file, obsolete, reason)} />
      )}
      {part === "approved" && shot && <ShotDrawer key={shot.shot_id} shot={shot} onClose={() => setSelectedShot(null)} />}
    </div>
  );
}
