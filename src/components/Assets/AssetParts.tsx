import { useContext, useState, type CSSProperties, type ReactNode } from "react";
import { assetImageUrl } from "../../lib/assetImage";
import type { AssetEntry } from "../../types";
import { Icon } from "../Shared/Icon";
import { NoMeshClasses } from "./noMesh";
import { DetailDrawer } from "../Viz";
import {
  STATUS_COLOR,
  STATUS_LABEL,
  budgetOf,
  budgetShare,
  canCopyPrompt,
  formatCount,
  isOverBudget,
  isStatus,
  missingLicence,
  type AssetStatus,
  type Budgets,
} from "./model";

function Preview({ asset, large = false }: { asset: AssetEntry; large?: boolean }) {
  const [failed, setFailed] = useState(false);
  const className = `lt-asset-preview${large ? " lt-asset-preview--large" : ""}`;
  if (!asset.preview || failed) {
    return (
      <span className={`${className} lt-asset-preview--none`} aria-hidden={!large || undefined}>
        <Icon name="assets" size={large ? 30 : 20} />
        {large && <small>{asset.preview ? "The preview cannot load." : "No preview picture."}</small>}
      </span>
    );
  }
  return <img className={className} src={assetImageUrl(asset.preview)} alt={`Preview of ${asset.name || asset.id}`} loading="lazy" draggable={false} onError={() => setFailed(true)} />;
}

/** The triangle count against the budget of the asset class. */
export function TriangleBar({ asset, budgets }: { asset: AssetEntry; budgets: Budgets }) {
  const noMesh = useContext(NoMeshClasses);
  if (asset.class && noMesh.has(asset.class)) return <span className="lt-asset-tris lt-dim">No mesh: no triangle budget</span>;
  const budget = budgetOf(asset, budgets);
  const share = budgetShare(asset, budgets);
  const over = isOverBudget(asset, budgets);
  if (asset.triangles === null) return <span className="lt-asset-tris lt-dim">Triangles not measured</span>;
  const label = budget === null ? `${formatCount(asset.triangles)} triangles, no budget for ${asset.class || "the class"}` : `${formatCount(asset.triangles)} of ${formatCount(budget)} triangles`;
  return (
    <span className={`lt-asset-tris${over ? " lt-asset-tris--over" : ""}`}>
      <span className="lt-asset-tris-track" role="img" aria-label={label}>
        <span className="lt-asset-tris-fill" style={{ width: `${Math.min(share ?? 0, 1) * 100}%` }} />
      </span>
      <span className="lt-asset-tris-text">{label}</span>
    </span>
  );
}

function Flags({ asset, budgets }: { asset: AssetEntry; budgets: Budgets }) {
  const over = isOverBudget(asset, budgets);
  const licence = missingLicence(asset);
  if (!over && !licence) return null;
  return (
    <span className="lt-asset-flags">
      {over && (
        <span className="lt-chip lt-asset-flag lt-asset-flag--crit">
          <Icon name="warning" size={11} /> over budget
        </span>
      )}
      {licence && (
        <span className="lt-chip lt-asset-flag lt-asset-flag--warn">
          <Icon name="bang" size={11} /> no licence
        </span>
      )}
    </span>
  );
}

function CopyPrompt({ asset, onCopy, compact = false }: { asset: AssetEntry; onCopy: (text: string) => void; compact?: boolean }) {
  if (!canCopyPrompt(asset)) return null;
  return (
    <button type="button" className={`lt-btn lt-btn--ghost${compact ? " lt-asset-copy" : ""}`} aria-label={`Copy the prompt of ${asset.name || asset.id}`} onClick={() => onCopy(asset.prompt)}>
      <Icon name="content_copy" size={13} />
      Copy prompt
    </button>
  );
}

export function AssetCard({ asset, budgets, selected, onOpen, onCopy }: { asset: AssetEntry; budgets: Budgets; selected: boolean; onOpen: () => void; onCopy: (text: string) => void }) {
  const over = isOverBudget(asset, budgets);
  return (
    <article className={["lt-asset", selected ? "is-selected" : "", over ? "is-over" : ""].filter(Boolean).join(" ")} aria-label={asset.name || asset.id}>
      <button type="button" className="lt-asset-open" aria-pressed={selected} aria-label={`Open ${asset.name || asset.id}`} onClick={onOpen}>
        <Preview asset={asset} />
        <span className="lt-asset-body">
          <span className="lt-asset-name">{asset.name || asset.id}</span>
          <span className="lt-asset-meta">
            <span className="lt-chip lt-chip--mono">{asset.class || "no class"}</span>
            <span>{asset.generator ? `${asset.source} · ${asset.generator}` : asset.source}</span>
            {asset.cost > 0 && <span className="lt-asset-cost">{formatCount(asset.cost)} {asset.source === "generator" ? "credits" : "cost"}</span>}
          </span>
        </span>
      </button>
      <TriangleBar asset={asset} budgets={budgets} />
      <Flags asset={asset} budgets={budgets} />
      <CopyPrompt asset={asset} onCopy={onCopy} compact />
    </article>
  );
}

export function BoardColumn({ status, children, count }: { status: AssetStatus; count: number; children: ReactNode }) {
  return (
    <section className="lt-asset-col" style={{ "--col": STATUS_COLOR[status] } as CSSProperties} aria-label={`${STATUS_LABEL[status]}: ${count} ${count === 1 ? "asset" : "assets"}`}>
      <header className="lt-asset-col-head">
        <i aria-hidden="true" />
        <span>{STATUS_LABEL[status]}</span>
        <b>{count}</b>
      </header>
      <div className="lt-asset-col-body">{count === 0 ? <p className="lt-asset-col-empty">No assets</p> : children}</div>
    </section>
  );
}

export interface AssetDrawerProps {
  asset: AssetEntry;
  budgets: Budgets;
  busy: boolean;
  onClose: () => void;
  onCopy: (text: string) => void;
  onVerdict: (approve: boolean, note: string) => void;
}

export function AssetDrawer({ asset, budgets, busy, onClose, onCopy, onVerdict }: AssetDrawerProps) {
  const [note, setNote] = useState("");
  const status = isStatus(asset.status) ? STATUS_LABEL[asset.status] : asset.status;
  return (
    <DetailDrawer className="lt-asset-drawer" title={asset.name || asset.id} subtitle={`${asset.id} · ${asset.class || "no class"} · ${asset.source} · ${status}`} ariaLabel="Asset details" onClose={onClose}>
      <Preview asset={asset} large />
      <Flags asset={asset} budgets={budgets} />
      <dl className="lt-asset-fields">
        <div>
          <dt>Triangles</dt>
          <dd>
            <TriangleBar asset={asset} budgets={budgets} />
          </dd>
        </div>
        <div>
          <dt>Source</dt>
          <dd>{asset.generator ? `${asset.source} · ${asset.generator}` : asset.source}</dd>
        </div>
        <div>
          <dt>Licence</dt>
          <dd>{missingLicence(asset) ? <span className="lt-asset-missing">No licence recorded</span> : asset.licence}</dd>
        </div>
        <div>
          <dt>Cost</dt>
          <dd>{asset.cost > 0 ? `${formatCount(asset.cost)} ${asset.source === "generator" ? "credits" : ""}`.trim() : "none"}</dd>
        </div>
        {asset.path && (
          <div>
            <dt>File</dt>
            <dd>
              <code>{asset.path}</code>
            </dd>
          </div>
        )}
        <div>
          <dt>Updated</dt>
          <dd>
            {asset.updated ? asset.updated.slice(0, 16).replace("T", " ") : "unknown"}
            {asset.by ? ` · by ${asset.by}` : ""}
          </dd>
        </div>
      </dl>
      {asset.prompt.trim() && (
        <section className="lt-asset-prompt" aria-label="Generator prompt">
          <div className="lt-asset-prompt-head">
            <span>Prompt</span>
            <CopyPrompt asset={asset} onCopy={onCopy} />
          </div>
          <pre>{asset.prompt}</pre>
        </section>
      )}
      {asset.note && (
        <section className="lt-asset-note" aria-label="Last note">
          <span>Last note</span>
          <p>{asset.note}</p>
        </section>
      )}
      {asset.status === "in-review" && (
        <form
          className="lt-asset-verdict"
          aria-label="Operator verdict"
          onSubmit={(event) => {
            event.preventDefault();
          }}
        >
          <label htmlFor="asset-note">Note for the agent</label>
          <textarea id="asset-note" value={note} placeholder="What to keep or what to change. A rejection needs a note." onChange={(event) => setNote(event.target.value)} />
          <div className="lt-asset-verdict-actions">
            <button type="button" className="lt-btn lt-btn--ghost" disabled={busy || !note.trim()} onClick={() => onVerdict(false, note.trim())}>
              Reject
            </button>
            <button type="button" className="lt-btn lt-btn--primary" disabled={busy} onClick={() => onVerdict(true, note.trim())}>
              Approve
            </button>
          </div>
        </form>
      )}
    </DetailDrawer>
  );
}
