import "./codeLinks.css";
import { useEffect, useState } from "react";
import * as commands from "../../lib/commands";
import type { CodeSnapshot, CodeSnapshotHead } from "../../types";
import { Icon } from "../Shared/Icon";
import { formatInteger } from "../Viz";
import { areaDeltas, hotFiles, sameDataRule, signed } from "./model";
import { useCodeHistory } from "./useCodeAnalysis";

interface Loaded {
  key: string;
  current: CodeSnapshot | null;
  previous: CodeSnapshot | null;
}

/** The snapshot of `milestone` and the snapshot before it. `null` while they load. */
function useSnapshotPair(milestone: string | null, before: string | null): Loaded | null {
  const key = `${milestone ?? ""}|${before ?? ""}`;
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  useEffect(() => {
    if (!milestone) return;
    let alive = true;
    const read = (id: string | null) => (id ? commands.getCodeSnapshot(id).catch(() => null) : Promise.resolve(null));
    void Promise.all([read(milestone), read(before)]).then(([current, previous]) => {
      if (alive) setLoaded({ key, current: current ?? null, previous: previous ?? null });
    });
    return () => {
      alive = false;
    };
  }, [key, milestone, before]);
  return loaded && loaded.key === key ? loaded : null;
}

/** False when the snapshot before this one has a different rule for data files. */
function comparable(heads: CodeSnapshotHead[], index: number): boolean {
  const now = heads[index];
  const before = heads[index - 1];
  return !now || !before || sameDataRule(before.totals, now.totals);
}

/** The lines that a milestone added, or all its lines when the snapshot before it is not comparable. */
function linesText(heads: CodeSnapshotHead[], index: number): string {
  const now = heads[index]?.totals.prod_code ?? 0;
  if (!comparable(heads, index)) return `${formatInteger(now)} lines in total`;
  return `${signed(now - (heads[index - 1]?.totals.prod_code ?? 0))} lines`;
}

/** Pulse: the result of the last milestone that has a code snapshot, with a link to the Code analysis page. */
export function CodePulseCard({ onOpen }: { onOpen: (milestone: string) => void }) {
  const heads = useCodeHistory();
  const index = heads.length - 1;
  const milestone = heads[index]?.milestone ?? null;
  const pair = useSnapshotPair(milestone, null);
  if (!milestone) return null;
  const hot = pair?.current ? hotFiles(pair.current).length : null;
  return (
    <button type="button" className="lt-code-link" onClick={() => onOpen(milestone)}>
      <Icon name="code_analysis" size={15} />
      <span>
        <strong>{milestone}</strong> analysed: {linesText(heads, index)}
        {hot !== null ? `, ${hot} hot ${hot === 1 ? "file" : "files"}` : ""}
      </span>
      <span className="lt-code-link-go">
        Open the code analysis
        <Icon name="arrow" size={12} />
      </span>
    </button>
  );
}

interface MilestoneCodeLineProps {
  milestone: string;
  /** The heads of the milestone snapshots, oldest first. */
  heads: CodeSnapshotHead[];
  onOpen: (milestone: string) => void;
}

/** Roadmap: the code that a milestone added, and the areas that changed most. Nothing when the milestone has no snapshot. */
export function MilestoneCodeLine({ milestone, heads, onOpen }: MilestoneCodeLineProps) {
  const index = heads.findIndex((head) => head.milestone === milestone);
  const before = index > 0 ? (heads[index - 1]?.milestone ?? null) : null;
  const pair = useSnapshotPair(index >= 0 ? milestone : null, before);
  if (index < 0) return null;
  const areas = pair?.current && comparable(heads, index) ? areaDeltas(pair.previous, pair.current).slice(0, 3) : [];
  return (
    <button type="button" className="lt-code-link lt-code-link--line" onClick={() => onOpen(milestone)}>
      <Icon name="code_analysis" size={14} />
      <span>
        Code: <strong>{linesText(heads, index)}</strong>
        {areas.length > 0 ? ` · ${areas.map((area) => `${area.name} ${signed(area.delta)}`).join(", ")}` : ""}
      </span>
      <span className="lt-code-link-go">
        Open the code analysis
        <Icon name="arrow" size={12} />
      </span>
    </button>
  );
}
