import "./codeAnalysis.css";
import { useCallback, useEffect, useMemo, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { openWorkspaceFile } from "../../lib/commands";
import type { CodeFile, CodeNoteStep } from "../../types";
import { EmptyState, KpiTile, Legend, Skeleton, TooltipRows, formatInteger, useElementSize } from "../Viz";
import { CouplingGraph } from "./CouplingGraph";
import { DetailsPanel } from "./DetailsPanel";
import { GrowthChart } from "./GrowthChart";
import { RiskChart } from "./RiskChart";
import { Scrubber } from "./Scrubber";
import { StructureChart } from "./StructureChart";
import { TourPanel } from "./TourPanel";
import { Treemap } from "./Treemap";
import {
  CHAPTERS,
  CHURN_RAMP,
  COMPLEXITY_MAX,
  COMPLEXITY_RAMP,
  LENSES,
  TESTS_MAX,
  TESTS_RAMP,
  areaList,
  areaOf,
  sameDataRule,
  churnColor,
  complexityColor,
  detailSnapshot,
  dreamPrompt,
  fileSize,
  isChapter,
  isLens,
  languageColor,
  testsColor,
  type Chapter,
  type CodePoint,
  type Lens,
} from "./model";
import { takeCodeAnalysisFile, takeCodeAnalysisTarget } from "./target";
import { useCodeAnalysis } from "./useCodeAnalysis";

const PLAY_STEP_MS = 900;

interface Focus {
  area: string | null;
  file: string | null;
  pair: string[] | null;
}

const NO_FOCUS: Focus = { area: null, file: null, pair: null };

/** A colour of the palette on the page surface: bright enough for a tile, quiet enough for its label. */
function tint(color: string): string {
  return `color-mix(in srgb, ${color} 58%, var(--bg-2))`;
}

/** The Code analysis page: the code snapshots of the project as a guided exploration. */
export function CodeAnalysisView() {
  const { loading, error, points } = useCodeAnalysis();

  if (loading) {
    return (
      <div className="lt-ca" aria-busy="true">
        <Skeleton height={86} />
        <Skeleton height={420} />
      </div>
    );
  }
  if (error) {
    return (
      <div className="lt-ca">
        <EmptyState title="The code snapshots are not available" hint={error} />
      </div>
    );
  }
  if (points.length === 0) {
    return (
      <div className="lt-ca">
        <EmptyState
          title="No code snapshot yet"
          hint="The sidecar writes a snapshot of the code when a milestone is done. To get one now, ask the lead to run lite_code_snapshot."
        />
      </div>
    );
  }
  return <Explorer points={points} />;
}

function Explorer({ points }: { points: CodePoint[] }) {
  const { showToast } = useWorkspace();
  const last = points.length - 1;
  // A link from Pulse or from the Roadmap can ask for a milestone.
  const [target] = useState(() => takeCodeAnalysisTarget());
  const [fileTarget] = useState(() => takeCodeAnalysisFile());
  const [picked, setPicked] = useState<number | null>(null);
  const targetIndex = target ? points.findIndex((point) => point.milestone === target) : -1;
  const index = Math.max(0, Math.min(last, picked ?? (targetIndex >= 0 ? targetIndex : last)));

  const [chapter, setChapter] = useState<Chapter>("map");
  const [lens, setLens] = useState<Lens>("area");
  const [zoom, setZoom] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(fileTarget);
  const [focus, setFocus] = useState<Focus>(NO_FOCUS);
  const [tab, setTab] = useState<"tour" | "details">(fileTarget ? "details" : "tour");
  const [tour, setTour] = useState<{ key: string; step: number }>({ key: "", step: 0 });
  const [wantPlay, setWantPlay] = useState(false);
  const [stageRef, stageSize] = useElementSize<HTMLDivElement>();

  const point = points[index] ?? points[last];
  const previous = index > 0 ? points[index - 1] : undefined;
  const areas = useMemo(() => areaList(points), [points]);
  const detail = useMemo(() => detailSnapshot(points), [points]);
  const playing = wantPlay && index < last;
  const step = point && tour.key === point.key ? tour.step : 0;

  useEffect(() => {
    if (!playing) return undefined;
    const timer = window.setInterval(() => setPicked((value) => Math.min(last, (value ?? index) + 1)), PLAY_STEP_MS);
    return () => window.clearInterval(timer);
  }, [playing, last, index]);

  const moveTo = useCallback((next: number) => {
    setWantPlay(false);
    setPicked(next);
  }, []);

  const togglePlay = () => {
    if (playing) {
      setWantPlay(false);
      return;
    }
    if (index >= last) setPicked(0);
    setWantPlay(true);
  };

  const select = useCallback((path: string) => {
    setSelected(path);
    setTab("details");
  }, []);

  const openChapter = (next: Chapter) => {
    setChapter(next);
    setFocus(NO_FOCUS);
  };

  /** A step of the tour moves the page: chapter, lens, and the area, file or pair that it shows. */
  const applyStep = (next: number, steps: CodeNoteStep[]) => {
    if (!point) return;
    setTour({ key: point.key, step: next });
    const target = steps[next]?.focus;
    if (!target) return;
    if (isChapter(target.chapter)) setChapter(target.chapter);
    if (isLens(target.lens ?? undefined)) setLens(target.lens as Lens);
    setZoom(null);
    setFocus({ area: target.area ?? null, file: target.file ?? null, pair: target.pair && target.pair.length === 2 ? target.pair : null });
    if (target.file) setSelected(target.file);
  };

  const fills = useMemo(() => {
    const byPath = new Map((detail?.files ?? []).map((file) => [file.path, file]));
    const maxCommits = Math.max(...(detail?.files ?? []).map((file) => file.commits ?? 0), 1);
    const churn = churnColor(maxCommits);
    const known = new Set(areas.map((area) => area.id));
    const share = new Map<string, { code: number; tests: number }>();
    for (const file of point?.snapshot.files ?? []) {
      const id = areaOf(file, known);
      const sum = share.get(id) ?? { code: 0, tests: 0 };
      sum.code += file.code;
      sum.tests += file.test_code;
      share.set(id, sum);
    }
    const color = new Map(areas.map((area) => [area.id, area.color]));
    const testShare = (area: string) => {
      const sum = share.get(area);
      return sum && sum.code + sum.tests > 0 ? sum.tests / (sum.code + sum.tests) : 0;
    };
    const fill = (file: CodeFile, area: string): string => {
      if (lens === "area") return tint(color.get(area) ?? "var(--dim)");
      if (lens === "language") return tint(languageColor(file.language));
      if (lens === "tests") return tint(testsColor(testShare(area)));
      const data = byPath.get(file.path);
      if (lens === "complexity") return data?.max_cognitive !== undefined ? tint(complexityColor(data.max_cognitive)) : "var(--glass-2)";
      return data?.commits !== undefined ? tint(churn(data.commits)) : "var(--glass-2)";
    };
    return { fill, byPath, maxCommits, testShare };
  }, [detail, areas, point, lens]);

  if (!point) return null;

  const width = stageSize.width || 900;
  const height = stageSize.height || 520;
  const totals = point.snapshot.totals;
  const before = previous?.snapshot.totals;
  // The lines of two snapshots with a different rule for data files are not comparable.
  const ruleChanged = before !== undefined && !sameDataRule(before, totals);
  const lines = ruleChanged ? undefined : before;
  // A sparkline has no place for a mark: it shows only the snapshots with the same rule.
  const trend = points.filter((item) => sameDataRule(item.snapshot.totals, totals));
  const dataLines = totals.data_lines ?? 0;
  const since = previous ? `since ${previous.label}` : undefined;
  const quality = detail?.quality ?? null;
  const qualityStale = quality ? detail?.quality_stale : point.snapshot.quality_stale;
  const detailLabel = detail?.milestone ?? "now";
  const languages = [...new Set(point.snapshot.files.map((file) => file.language))].slice(0, 8);
  const zoomArea = zoom ? areas.find((area) => area.id === zoom) : undefined;

  const tileTip = (file: CodeFile) => {
    const data = fills.byPath.get(file.path);
    const rows: Array<[string, string]> = [
      ["Area", areas.find((area) => area.id === (file.area ?? ""))?.name ?? "Unmapped"],
      ["Language", file.language],
      ["Lines", formatInteger(fileSize(file))],
    ];
    if (file.tests > 0) rows.push(["Tests", formatInteger(file.tests)]);
    if (data?.commits !== undefined) rows.push(["Commits", formatInteger(data.commits)]);
    if (data?.max_cognitive !== undefined) rows.push(["Max complexity", formatInteger(data.max_cognitive)]);
    return <TooltipRows title={file.path} rows={rows} />;
  };

  const copy = (text: string, done: string) => {
    void navigator.clipboard
      .writeText(text)
      .then(() => showToast(done))
      .catch(() => showToast("The clipboard is not available."));
  };

  return (
    <div className="lt-ca">
      <div className="lt-ca-kpis">
        <KpiTile label="Production code" value={totals.prod_code} format={formatInteger} delta={lines ? totals.prod_code - lines.prod_code : undefined} deltaLabel={since} deltaGood="none" spark={trend.map((item) => item.snapshot.totals.prod_code)} hint="lines" />
        <KpiTile label="Test code" value={totals.test_code} format={formatInteger} delta={lines ? totals.test_code - lines.test_code : undefined} deltaLabel={since} deltaGood="up" color="var(--good)" spark={trend.map((item) => item.snapshot.totals.test_code)} hint="lines" />
        <KpiTile label="Automated tests" value={totals.tests} format={formatInteger} delta={before ? totals.tests - before.tests : undefined} deltaLabel={since} deltaGood="up" color="var(--good)" hint="tests" />
        <KpiTile label="Source files" value={totals.source_files} format={formatInteger} delta={lines ? totals.source_files - lines.source_files : undefined} deltaLabel={since} deltaGood="none" color="var(--violet)" hint="files" />
        {quality && <KpiTile label="Functions" value={quality.functions} format={formatInteger} now={detailLabel} color="var(--violet)" hint={`${formatInteger(quality.cognitive_over_30)} with high complexity`} />}
        {quality && quality.median_maintainability !== null && (
          <KpiTile label="Median maintainability" value={quality.median_maintainability} format={(value) => value.toFixed(0)} now={detailLabel} color="var(--warn)" hint="0 = poor · 100 = good" />
        )}
      </div>
      {qualityStale && (
        <p className="lt-ca-quality-stale" role="status">
          <strong>The quality data can be old.</strong> {qualityStale}
        </p>
      )}
      {ruleChanged && previous && (
        <p className="lt-ca-not-analyzed" role="note">
          <strong>The rule for data files changed.</strong> One of these two snapshots counts data files, such as JSON, as code. Thus the page does not show the change of the lines since {previous.label}.
        </p>
      )}
      {detail?.not_analyzed?.map((note) => (
        <p key={note} className="lt-ca-not-analyzed" role="note">
          <strong>Not analysed.</strong> {note}
        </p>
      ))}
      {(point.snapshot.metrics.length > 0 || dataLines > 0) && (
        <div className="lt-ca-metrics" aria-label="Project metrics">
          {dataLines > 0 && (
            <span className="lt-chip" title="JSON, YAML, TOML and other data files. They are not in the code figures.">
              Data files
              <strong>{formatInteger(dataLines)} lines</strong>
            </span>
          )}
          {point.snapshot.metrics.map((metric) => (
            <span key={metric.key} className="lt-chip" title={`Set by ${metric.by} on ${metric.updated}`}>
              {metric.label}
              <strong>
                {formatInteger(metric.value)}
                {metric.unit ? ` ${metric.unit}` : ""}
              </strong>
            </span>
          ))}
        </div>
      )}

      <div className="lt-ca-bar">
        <div className="lt-tabs lt-ca-chapters" role="tablist" aria-label="Chapters">
          {CHAPTERS.map((item, position) => (
            <button key={item.id} type="button" role="tab" aria-selected={chapter === item.id} onClick={() => openChapter(item.id)}>
              <span className="lt-ca-chapter-n">{position + 1}</span>
              {item.label}
            </button>
          ))}
        </div>
        {chapter === "map" && (
          <div className="lt-ca-lenses" role="group" aria-label="Colour the map by">
            <span className="lt-ca-side-label">Colour by</span>
            {LENSES.map((item) => (
              <button key={item.id} type="button" className="lt-chip lt-chip--btn" aria-pressed={lens === item.id} onClick={() => setLens(item.id)}>
                {item.label}
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="lt-ca-body">
        <section className="lt-ca-main" aria-label={CHAPTERS.find((item) => item.id === chapter)?.label}>
          {chapter === "map" && (
            <div className="lt-ca-crumbs">
              <button type="button" className="lt-ca-crumb" disabled={!zoomArea} onClick={() => setZoom(null)}>
                All areas
              </button>
              {zoomArea && (
                <>
                  <span aria-hidden="true">›</span>
                  <span className="lt-ca-crumb" aria-current="location">
                    {zoomArea.name}
                  </span>
                </>
              )}
              <span className="lt-ca-crumb-hint">{zoomArea ? zoomArea.description : "Each tile is a file · its surface is its lines · click an area name to zoom"}</span>
            </div>
          )}
          <div className="lt-ca-stage" ref={stageRef}>
            {/* The key starts the entry animation again for each chapter. */}
            <div className="lt-ca-stage-inner" key={chapter}>
              {chapter === "map" && (
                <Treemap
                  width={width}
                  height={height}
                  files={point.snapshot.files}
                  areas={areas}
                  zoom={zoom}
                  fill={fills.fill}
                  tip={tileTip}
                  selected={selected}
                  focusArea={focus.area}
                  focusFile={focus.file}
                  onZoom={setZoom}
                  onSelect={select}
                />
              )}
              {chapter === "growth" && <GrowthChart width={width} height={height} points={points} areas={areas} index={index} focusArea={focus.area} onIndex={moveTo} />}
              {chapter === "risk" && <RiskChart width={width} height={height} snapshot={detail} areas={areas} selected={selected} focusFile={focus.file} onSelect={select} />}
              {chapter === "structure" && <StructureChart width={width} height={height} snapshot={detail} areas={areas} focusArea={focus.area} />}
              {chapter === "coupling" && <CouplingGraph width={width} height={height} snapshot={detail} areas={areas} selected={selected} focusPair={focus.pair} onSelect={select} />}
            </div>
          </div>
          {chapter === "structure" && quality && (
            <div className="lt-ca-quality-note">
              <p>Acyclicity uses name matches from the index. Some matches can be incorrect.</p>
              <p>
                <strong>{formatInteger(quality.dead_functions)} possible dead functions.</strong>{" "}
                The index uses name matches. Check the functions with the compiler before you plan work.
              </p>
            </div>
          )}
          <div className="lt-ca-legend">
            {chapter === "map" && lens === "language" ? (
              <Legend items={languages.map((language) => ({ label: language, color: languageColor(language) }))} />
            ) : chapter === "map" && lens === "complexity" ? (
              <Ramp label="Max cognitive complexity of a function" colors={COMPLEXITY_RAMP} low="0" high={`${COMPLEXITY_MAX}+`} note={`From ${detailLabel}`} />
            ) : chapter === "map" && lens === "churn" ? (
              <Ramp label="Commits that changed the file" colors={CHURN_RAMP} low="0" high={formatInteger(fills.maxCommits)} note={`From ${detailLabel}`} />
            ) : chapter === "map" && lens === "tests" ? (
              <Ramp label="Share of test code in the area" colors={TESTS_RAMP} low="0%" high={`${Math.round(TESTS_MAX * 100)}%+`} />
            ) : (
              <Legend items={areas.map((area) => ({ label: area.name, color: area.color }))} />
            )}
          </div>
        </section>

        <aside className="lt-ca-side" aria-label="Guided tour and details">
          <div className="lt-tabs" role="tablist">
            <button type="button" role="tab" aria-selected={tab === "tour"} onClick={() => setTab("tour")}>
              Guided tour
            </button>
            <button type="button" role="tab" aria-selected={tab === "details"} onClick={() => setTab("details")}>
              Details
            </button>
          </div>
          {tab === "tour" ? (
            <TourPanel point={point} step={step} onStep={(next) => applyStep(next, point.note?.steps ?? [])} onCopyPrompt={(prompt) => copy(prompt, "Prompt copied. Give it to the lead.")} />
          ) : (
            <DetailsPanel
              path={selected}
              points={points}
              index={index}
              areas={areas}
              detail={detail}
              onOpen={(path) => void openWorkspaceFile(path).catch((reason: unknown) => showToast(`The file did not open: ${String(reason)}`))}
              onDream={(file, at) => copy(dreamPrompt(file, at), "Dream prompt copied. Give it to the lead.")}
            />
          )}
        </aside>
      </div>

      <Scrubber points={points} index={index} playing={playing} onIndex={moveTo} onPlay={togglePlay} />
    </div>
  );
}

function Ramp({ label, colors, low, high, note }: { label: string; colors: string[]; low: string; high: string; note?: string }) {
  return (
    <div className="lt-ca-ramp">
      <span>{label}</span>
      <span className="lt-ca-ramp-end">{low}</span>
      <i style={{ background: `linear-gradient(90deg, ${colors.map(tint).join(", ")})` }} />
      <span className="lt-ca-ramp-end">{high}</span>
      {note && <span className="lt-ca-ramp-note">{note}</span>}
    </div>
  );
}
