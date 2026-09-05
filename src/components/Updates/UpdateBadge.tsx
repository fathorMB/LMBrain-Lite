import { Icon } from "../Shared/Icon";
import { install, progressPercent, useUpdates } from "../../lib/updates";
import "./updates.css";

/**
 * The title-bar control, shown after the workspace name.
 *
 * It renders nothing when there is nothing to do. A permanent "you are up to
 * date" badge teaches the operator to stop looking at that corner, so the
 * absence of the control is the up-to-date state; Settings answers the question
 * when they actually want to ask it.
 */
export function UpdateBadge() {
  const { status, installing, progress } = useUpdates();
  const version = status?.available_version;
  if (!version) return null;

  const percent = progressPercent(progress);
  const label = installing
    ? percent === null
      ? `Installing version ${version}`
      : `Installing version ${version}, ${percent}% downloaded`
    : `Install update to version ${version}`;

  return (
    <button
      type="button"
      className="lt-update-badge"
      aria-label={label}
      title={label}
      disabled={installing}
      aria-busy={installing}
      onClick={() => void install()}
    >
      <Icon name="download" size={12} />
      {installing ? (
        <span>{percent === null ? "Installing…" : `Installing ${percent}%`}</span>
      ) : (
        <span>Update to {version}</span>
      )}
    </button>
  );
}
