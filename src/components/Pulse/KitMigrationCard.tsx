import { useEffect, useState } from "react";
import { Card, Eyebrow } from "../Shared/Card";
import { Icon } from "../Shared/Icon";
import { useWorkspace } from "../../hooks/useWorkspace";
import { migrateKit, previewKitMigration } from "../../lib/commands";
import { buildGamedevConversionPrompt, buildMigrationPrompt } from "../../lib/migrationPrompt";
import type { KitMigrationPreview } from "../../types";
import "./kitMigration.css";

/** States where the project kit is not simply current and matching. */
const NEEDS_ATTENTION = new Set([
  "migration-available",
  "migration-guidance-missing",
  "unknown-project-version",
  "unknown-bundled-version",
  "project-newer-than-app",
]);

function supportsGamedevConversion(version: string | null | undefined): boolean {
  const parts = version?.split(".").map((part) => Number(part));
  return Boolean(parts?.length === 3 && parts.every(Number.isFinite) && (parts[0]! > 1 || (parts[0] === 1 && parts[1]! >= 2)));
}

function conversionDismissedKey(path: string): string {
  return `lmbrain-lite.gamedev-conversion-dismissed:${path}`;
}


export function KitMigrationCard() {
  const { state, showToast, refreshWorkspaceData } = useWorkspace();
  const workspace = state.currentWorkspace;
  const status = workspace?.kit_migration_status ?? "";
  const projectVersion = workspace?.project_kit_version || workspace?.kit_version;
  const [dismissed, setDismissed] = useState(() => Boolean(workspace && localStorage.getItem(conversionDismissedKey(workspace.path))));
  const canConvert =
    Boolean(workspace) &&
    !dismissed &&
    status === "up-to-date" &&
    supportsGamedevConversion(projectVersion) &&
    (workspace?.profile ?? "standard") === "standard";
  const relevant = canConvert || (Boolean(workspace) && NEEDS_ATTENTION.has(status));
  const behind = status === "migration-available" || status === "migration-guidance-missing";

  const [preview, setPreview] = useState<KitMigrationPreview | null>(null);
  const [migrating, setMigrating] = useState(false);
  const [confirming, setConfirming] = useState(false);

  useEffect(() => {
    if (!behind) return;
    let cancelled = false;
    previewKitMigration()
      .then((result) => {
        if (!cancelled) setPreview(result);
      })
      .catch(() => {
        // A preview that cannot be built is not fatal: the prompt still works.
        if (!cancelled) setPreview(null);
      });
    return () => {
      cancelled = true;
    };
  }, [behind, workspace?.path, workspace?.project_kit_version]);

  if (!relevant || !workspace) return null;

  // The effect only fetches while behind; ignore a preview left from before.
  const plan = behind ? preview : null;
  const modified = plan?.locally_modified.length ?? 0;
  // A file with no baseline entry is not "unmodified" — it is unknown. A kit
  // installed before baselines existed has no baseline at all, so treating
  // unverified as safe would offer a one-click migration over edits nobody
  // can see. Only an entirely verified plan is offered for one click.
  const unverified =
    plan?.items.filter((item) => item.classification === "kit-owned-unverified").length ?? 0;
  const lossless = Boolean(plan?.can_migrate) && modified === 0 && unverified === 0;
  // A plan the core refuses to build carries the reason, such as a sub-agent
  // request that is still active. Say it instead of "0 files would be realigned".
  const blocked = plan && !plan.can_migrate ? plan.blocker_reason : null;

  const copyPrompt = async () => {
    const prompt = canConvert
      ? buildGamedevConversionPrompt(workspace.path)
      : buildMigrationPrompt({
          projectPath: workspace.path,
          projectVersion: projectVersion || "",
          bundledVersion: workspace.bundled_kit_version,
          status,
          bundledKitPath: workspace.bundled_kit_path,
          preview: plan,
        });
    try {
      await navigator.clipboard.writeText(prompt);
      showToast(`${canConvert ? "Conversion" : "Migration"} prompt copied. Paste it into the agent in your terminal.`);
    } catch {
      showToast("Could not copy to the clipboard.");
    }
  };

  const apply = async () => {
    if (!plan) return;
    setMigrating(true);
    try {
      const result = await migrateKit(plan.digest, true);
      showToast(`Kit migrated to ${result.current_version}. Previous kit kept in ${result.backed_up_to}.`);
      setConfirming(false);
      await refreshWorkspaceData();
    } catch (reason) {
      showToast(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setMigrating(false);
    }
  };

  return (
    <Card accent>
      <Eyebrow>Project kit</Eyebrow>
      {!canConvert && (
        <div className="lt-kitmig-versions">
          <span className="lt-mono">{projectVersion || "unknown"}</span>
          <Icon name="arrow" size={12} />
          <span className="lt-mono lt-kitmig-target">{workspace.bundled_kit_version || "unknown"}</span>
        </div>
      )}

      {canConvert ? (
        <p className="lt-kitmig-summary">
          This standard project can use the gamedev kit. The agent converts the existing game material with you.
        </p>
      ) : behind && blocked ? (
        <p className="lt-kitmig-summary">
          <span className="lt-kitmig-warn">The kit cannot be migrated yet: {blocked}.</span>
        </p>
      ) : behind ? (
        <p className="lt-kitmig-summary">
          {plan
            ? `${plan.items.length} kit file${plan.items.length === 1 ? "" : "s"} would be realigned. `
            : "This project is on an older kit. "}
          {plan && modified > 0 ? (
            <span className="lt-kitmig-warn">
              {modified} carr{modified === 1 ? "ies" : "y"} local edits a migration would discard.
            </span>
          ) : plan && unverified > 0 ? (
            <span className="lt-kitmig-warn">
              {unverified} cannot be checked for local edits: this kit was installed before the app
              recorded a baseline. Use the prompt so an agent can compare them with you.
            </span>
          ) : plan ? (
            "None carry local edits."
          ) : null}
        </p>
      ) : (
        <p className="lt-kitmig-summary">
          {status === "project-newer-than-app"
            ? "This project's kit is newer than the one the app bundles. Update the app, not the kit."
            : "The kit version could not be read, so the app cannot tell whether a migration is needed."}
        </p>
      )}

      <div className="lt-kitmig-actions">
        <button type="button" className="lt-btn lt-btn--primary" onClick={() => void copyPrompt()}>
          <Icon name="content_copy" size={13} />
          {canConvert ? "Convert to the gamedev kit" : "Copy migration prompt"}
        </button>
        {canConvert && (
          <button type="button" className="lt-btn lt-btn--ghost" onClick={() => {
            localStorage.setItem(conversionDismissedKey(workspace.path), "true");
            setDismissed(true);
          }}>
            Not a game project
          </button>
        )}
        {lossless && !confirming && (
          <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setConfirming(true)}>
            Migrate now
          </button>
        )}
      </div>

      {confirming && lossless && (
        <div className="lt-kitmig-confirm" role="group" aria-label="Confirm kit migration">
          <p>
            The kit files will be replaced with the {workspace.bundled_kit_version} versions. Your milestones, log,
            note, knowledge and skills are not touched, and the current kit is kept as a backup beside it.
          </p>
          <div className="lt-kitmig-actions">
            <button type="button" className="lt-btn lt-btn--primary" disabled={migrating} onClick={() => void apply()}>
              {migrating ? "Migrating…" : "Yes, migrate the kit"}
            </button>
            <button type="button" className="lt-btn lt-btn--ghost" disabled={migrating} onClick={() => setConfirming(false)}>
              Cancel
            </button>
          </div>
        </div>
      )}
    </Card>
  );
}
