import "./AssetsView.css";
import { useMemo, useState } from "react";
import { getAssetBoard, reviewAsset } from "../../lib/commands";
import { useAsyncResource } from "../../hooks/useAsyncResource";
import { useWorkspace } from "../../hooks/useWorkspace";
import { RefreshButton } from "../RefreshButton";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile, SegmentBar, Skeleton } from "../Viz";
import { AssetCard, AssetDrawer, BoardColumn } from "./AssetParts";
import { NoMeshClasses } from "./noMesh";
import {
  ASSET_STATUSES,
  FLAG_LICENCE,
  FLAG_OVER,
  FLAG_REVIEW,
  STATUS_COLOR,
  STATUS_LABEL,
  assetTotals,
  boardColumns,
  countBy,
  formatCount,
  matchesAsset,
} from "./model";

/** Assets (#80): a board of assets/manifest.json. The operator approves or rejects an asset in review. */
export function AssetsView() {
  const { state, showToast } = useWorkspace();
  const gamedev = state.currentWorkspace?.profile === "gamedev";
  const { data, loading, error, refresh } = useAsyncResource(getAssetBoard, [], { enabled: gamedev });
  const [query, setQuery] = useState("");
  const [classes, setClasses] = useState<string[]>([]);
  const [sources, setSources] = useState<string[]>([]);
  const [flag, setFlag] = useState<string>(CHIP_ALL);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const assets = useMemo(() => data?.assets ?? [], [data]);
  const budgets = useMemo(() => data?.triangle_budgets ?? {}, [data]);
  const noMesh = useMemo(() => new Set(data?.classes_without_mesh ?? []), [data]);
  const shown = useMemo(() => assets.filter((asset) => matchesAsset(asset, budgets, { query, classes, sources, flag })), [assets, budgets, query, classes, sources, flag]);

  if (!gamedev) return null;

  const copy = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      showToast("Prompt copied.");
    } catch {
      showToast("The clipboard is not available.");
    }
  };

  const verdict = async (id: string, approve: boolean, note: string) => {
    setBusy(true);
    try {
      await reviewAsset(id, approve, note);
      await refresh();
      showToast(approve ? "Asset approved. The note is in the log for the agent." : "Asset rejected. The note is in the log for the agent.");
    } catch (reason) {
      showToast(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setBusy(false);
    }
  };

  const header = (
    <header className="lt-assets-head">
      <div className="lt-assets-notice">
        <Icon name="assets" size={14} />
        <span>
          The lead records each asset with <code>lite_asset_set</code>. Approve or reject an asset in review here. Your note goes to the log for the agent.
        </span>
      </div>
      <RefreshButton loading={loading} onClick={() => void refresh()} />
    </header>
  );

  const problems = data && data.problems.length > 0 && (
    <div className="lt-warnbox" role="status">
      <Icon name="warning" size={14} />
      <ul className="lt-assets-problems">
        {data.problems.map((problem) => (
          <li key={problem}>{problem}</li>
        ))}
      </ul>
    </div>
  );

  let body;
  if (!data) {
    body = error ? (
      <div role="alert" className="lt-critbox">
        {error}
      </div>
    ) : (
      <Skeleton variant="block" height={200} label="Loading the asset manifest" />
    );
  } else if (assets.length === 0) {
    body = (
      <>
        {problems}
        <EmptyState
          illustration={<Icon name="assets" size={28} />}
          title={data.manifest_found ? "The asset manifest is empty" : "No asset manifest yet"}
          hint={
            <>
              Ask the lead to record each generated, store or procedural asset with <code>lite_asset_set</code>, as the <code>asset-intake</code> skill tells. The board shows the prompts, the
              triangle budgets, the licences and the costs.
            </>
          }
        />
      </>
    );
  } else {
    const totals = assetTotals(assets, budgets);
    const classCounts = countBy(assets.map((asset) => asset.class));
    const sourceCounts = countBy(assets.map((asset) => asset.source));
    const columns = boardColumns(shown);
    body = (
      <>
        {error && (
          <div role="alert" className="lt-critbox">
            {error}
          </div>
        )}
        {problems}
        <div className="lt-assets-kpis lt-stagger">
          <KpiTile label="In review" value={totals.inReview} color="var(--status-review)" hint={`of ${totals.total} assets`} />
          <KpiTile label="Generator credits" value={totals.credits} color="var(--violet)" hint="used by generator assets" />
          <KpiTile label="Without licence" value={totals.noLicence} color={totals.noLicence ? "var(--warn)" : "var(--good)"} hint="licence not recorded" />
          <KpiTile label="Over budget" value={totals.overBudget} color={totals.overBudget ? "var(--crit)" : "var(--good)"} hint="triangles above the class budget" />
        </div>
        <SegmentBar
          className="lt-assets-status"
          ariaLabel="Assets by status"
          legend
          segments={ASSET_STATUSES.map((status) => ({ label: STATUS_LABEL[status], value: totals.byStatus[status], color: STATUS_COLOR[status] }))}
        />
        <div className="lt-assets-filters">
          <label className="lt-assets-search">
            <Icon name="search" size={13} />
            <input type="search" value={query} placeholder="Search names, prompts, licences…" aria-label="Search the assets" onChange={(event) => setQuery(event.target.value)} />
          </label>
          <ChipFilter
            label="Show"
            value={flag}
            onChange={setFlag}
            allLabel="All"
            allCount={totals.total}
            options={[
              { value: FLAG_REVIEW, label: "In review", count: totals.inReview },
              { value: FLAG_OVER, label: "Over budget", count: totals.overBudget },
              { value: FLAG_LICENCE, label: "No licence", count: totals.noLicence },
            ]}
          />
          <ChipFilter label="Class" multiple value={classes} onChange={setClasses} options={[...classCounts.entries()].sort(([left], [right]) => left.localeCompare(right)).map(([value, count]) => ({ value, label: value || "no class", count }))} />
          <ChipFilter label="Source" multiple value={sources} onChange={setSources} options={[...sourceCounts.entries()].sort(([left], [right]) => left.localeCompare(right)).map(([value, count]) => ({ value, count }))} />
        </div>
        {shown.length === 0 ? (
          <EmptyState compact title="No assets match these filters" hint="Clear a chip or change the search." />
        ) : (
          <div className="lt-assets-board" aria-label={`Asset board: ${formatCount(shown.length)} assets`}>
            {columns.map((column) => (
              <BoardColumn key={column.status} status={column.status} count={column.assets.length}>
                {column.assets.map((asset) => (
                  <AssetCard
                    key={asset.id}
                    asset={asset}
                    budgets={budgets}
                    selected={asset.id === selectedId}
                    onOpen={() => setSelectedId((current) => (current === asset.id ? null : asset.id))}
                    onCopy={(text) => void copy(text)}
                  />
                ))}
              </BoardColumn>
            ))}
          </div>
        )}
      </>
    );
  }

  const selected = assets.find((asset) => asset.id === selectedId) ?? null;

  return (
    <NoMeshClasses.Provider value={noMesh}>
    <div className="lt-assets">
      <div className="lt-assets-main">
        {header}
        {body}
      </div>
      {selected && (
        <AssetDrawer
          key={`${selected.id}-${selected.status}`}
          asset={selected}
          budgets={budgets}
          busy={busy}
          onClose={() => setSelectedId(null)}
          onCopy={(text) => void copy(text)}
          onVerdict={(approve, note) => void verdict(selected.id, approve, note)}
        />
      )}
    </div>
    </NoMeshClasses.Provider>
  );
}
