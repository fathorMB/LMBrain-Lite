import { forwardRef, useEffect, useRef, type KeyboardEvent } from "react";
import type { WorkspaceCard, WorkspaceSummary } from "../../types";
import { Icon } from "../Shared/Icon";
import { ProgressRing, Skeleton, Sparkline, formatPercent, useTooltip } from "../Viz";
import { activityTotal, cardHealth, describeActivity, healthLabel, lastActivity, milestoneSegments } from "./model";

export interface WorkspaceCardViewProps {
  summary: WorkspaceSummary;
  card: WorkspaceCard | undefined;
  loading: boolean;
  index: number;
  selected: boolean;
  /** True when this card has the roving tab stop of the grid. */
  tabStop: boolean;
  confirmingRemove: boolean;
  onSelect: () => void;
  onOpen: () => void;
  onAskRemove: () => void;
  onConfirmRemove: () => void;
  onCancelRemove: () => void;
  onKeyDown: (event: KeyboardEvent<HTMLDivElement>) => void;
}

/** One recent workspace on the launch screen: name, branch, health, milestone progress and activity. */
export const WorkspaceCardView = forwardRef<HTMLDivElement, WorkspaceCardViewProps>(function WorkspaceCardView(
  { summary, card, loading, index, selected, tabStop, confirmingRemove, onSelect, onOpen, onAskRemove, onConfirmRemove, onCancelRemove, onKeyDown },
  ref,
) {
  const health = cardHealth(summary, card);
  const branch = card?.branch ?? summary.branch;
  const clean = card ? card.is_clean : summary.is_clean;
  const milestone = card?.active_milestone ?? null;
  const segments = milestoneSegments(card);
  const activity = lastActivity(card);
  const total = activityTotal(card);
  const removeRef = useRef<HTMLButtonElement | null>(null);
  // The confirmation takes the focus, so Enter confirms and Escape cancels.
  useEffect(() => {
    if (confirmingRemove) removeRef.current?.focus();
  }, [confirmingRemove]);
  const healthTip = useTooltip(healthLabel(health, card));
  const sparkTip = useTooltip(card?.has_kit ? describeActivity(card) : null);

  return (
    <div
      ref={ref}
      role="option"
      aria-selected={selected}
      tabIndex={tabStop ? 0 : -1}
      className={["lt-wscard", selected ? "lt-wscard--selected" : "", card && !card.exists ? "lt-wscard--missing" : ""].filter(Boolean).join(" ")}
      style={{ ["--i" as string]: index }}
      aria-label={`${summary.name}, ${healthLabel(health, card)}${milestone ? `, ${milestone.id} ${formatPercent(milestone.progress)}` : ""}. Enter opens it, Delete removes it from the list.`}
      onPointerEnter={onSelect}
      onFocus={onSelect}
      onClick={() => {
        if (!confirmingRemove) onOpen();
      }}
      onKeyDown={onKeyDown}
    >
      <div className="lt-wscard-head">
        <span className={`lt-wscard-dot lt-wscard-dot--${health}`} {...healthTip} tabIndex={-1} />
        <div className="lt-wscard-title">
          <div className="lt-wscard-name">{summary.name}</div>
          <div className="lt-wscard-path" title={summary.path}>
            {summary.path}
          </div>
        </div>
        <button
          type="button"
          className="lt-wscard-x"
          tabIndex={-1}
          aria-label={`Remove ${summary.name} from recent workspaces`}
          onClick={(event) => {
            event.stopPropagation();
            onAskRemove();
          }}
        >
          <Icon name="close" size={13} />
        </button>
      </div>

      <div className="lt-wscard-body">
        {loading && !card ? (
          <Skeleton variant="circle" width={54} height={54} />
        ) : milestone ? (
          <ProgressRing size={54} thickness={6} segments={segments} total={Math.max(milestone.total, 1)} ariaLabel={`${milestone.id} ${milestone.title}`}>
            <span className="lt-wscard-pct">{Math.round(milestone.progress * 100)}%</span>
          </ProgressRing>
        ) : (
          <span className="lt-wscard-ring-empty" aria-hidden="true">
            <Icon name={card && !card.exists ? "warning" : card?.has_kit === false ? "plus" : "roadmap"} size={16} />
          </span>
        )}
        <div className="lt-wscard-facts">
          <div className="lt-wscard-milestone">
            {loading && !card ? (
              <Skeleton width={120} />
            ) : milestone ? (
              <>
                <b>{milestone.id}</b> {milestone.title}
              </>
            ) : card && !card.exists ? (
              "The folder is not there any more"
            ) : card?.has_kit === false ? (
              "No kit yet: open it to initialise"
            ) : (
              "No active milestone"
            )}
          </div>
          <div className="lt-wscard-meta">
            {branch && (
              <span className="lt-wscard-branch">
                <Icon name="branch" size={11} />
                {branch}
              </span>
            )}
            {clean !== null && clean !== undefined && (
              <span className={`lt-wscard-clean${clean ? "" : " lt-wscard-clean--dirty"}`}>{clean ? "clean" : "dirty"}</span>
            )}
          </div>
        </div>
        <span className="lt-wscard-spark" {...sparkTip} tabIndex={-1}>
          {card?.has_kit ? (
            <Sparkline data={card.activity} width={86} height={28} ariaLabel={describeActivity(card)} color={total > 0 ? "var(--cyan)" : "var(--dim)"} />
          ) : loading ? (
            <Skeleton variant="block" width={86} height={28} />
          ) : null}
        </span>
      </div>

      <div className="lt-wscard-foot">
        {activity ? (
          <span>
            last activity by <b className="lt-wscard-actor">{activity.by}</b> · {activity.when}
          </span>
        ) : (
          <span>opened {summary.last_opened}</span>
        )}
      </div>

      {confirmingRemove && (
        <div className="lt-wscard-confirm" role="alertdialog" aria-label={`Remove ${summary.name} from the recent list?`}>
          <span>Remove from the recent list? The folder is not touched.</span>
          <button
            ref={removeRef}
            type="button"
            className="lt-btn lt-btn--danger"
            onClick={(event) => {
              event.stopPropagation();
              onConfirmRemove();
            }}
          >
            Remove
          </button>
          <button
            type="button"
            className="lt-btn lt-btn--ghost"
            onClick={(event) => {
              event.stopPropagation();
              onCancelRemove();
            }}
          >
            Keep
          </button>
        </div>
      )}
    </div>
  );
});
