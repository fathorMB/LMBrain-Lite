import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState } from "react";
import { useWorkspace } from "../../hooks/useWorkspace";
import { getKitChangelog } from "../../lib/commands";
import { MarkdownRenderer } from "../../lib/markdown";
import type { KitRelease } from "../../types";
import { Icon } from "../Shared/Icon";
import { EmptyState, Skeleton } from "../Viz";
import { SettingsSection } from "./SettingsParts";
import { KIT_STATUS, changeIssues, missingReleases, releaseState, type ReleaseState } from "./model";

const STATE_TEXT: Record<ReleaseState, string> = { missing: "not in this project", current: "this project", past: "older" };

/** Settings → About: the versions, the kit status and the kit history. */
export function AboutPanel({ onUpdates }: { onUpdates: () => void }) {
  const { state } = useWorkspace();
  const workspace = state.currentWorkspace;
  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [releases, setReleases] = useState<KitRelease[] | null>(null);
  const [historyError, setHistoryError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    getVersion()
      .then((version) => {
        if (alive) setAppVersion(version);
      })
      .catch(() => {});
    getKitChangelog()
      .then((list) => {
        if (alive) setReleases(list ?? []);
      })
      .catch((reason: unknown) => {
        if (!alive) return;
        setReleases([]);
        setHistoryError(reason instanceof Error ? reason.message : String(reason));
      });
    return () => {
      alive = false;
    };
  }, []);

  const projectVersion = workspace?.project_kit_version || workspace?.kit_version || null;
  const status = workspace ? KIT_STATUS[workspace.kit_migration_status] : null;
  const missing = missingReleases(releases ?? [], projectVersion);
  const missingChanges = missing.reduce((total, release) => total + release.changes.length, 0);

  return (
    <div className="lt-set-cards">
      <div className="lt-set-versions">
        <div className="lt-set-version">
          <span className="lt-set-version-label">Application</span>
          <span className="lt-set-version-value">{appVersion ?? "—"}</span>
          <button type="button" className="lt-btn lt-btn--ghost" onClick={onUpdates}>
            Check for updates
          </button>
        </div>
        <div className={`lt-set-version${status?.tone === "warn" ? " is-warn" : ""}`}>
          <span className="lt-set-version-label">Project kit</span>
          <span className="lt-set-version-value">{projectVersion ?? "No workspace"}</span>
          {status && <span className={`lt-set-state lt-set-state--${status.tone}`}>{status.label}</span>}
        </div>
        <div className="lt-set-version">
          <span className="lt-set-version-label">Project profile</span>
          <span className="lt-set-version-value">{workspace?.profile || "standard"}</span>
          <span className="lt-dim">{workspace?.profile === "gamedev" ? `engine ${workspace.engine || "custom"}` : "general software work"}</span>
        </div>
        <div className="lt-set-version">
          <span className="lt-set-version-label">Bundled kit</span>
          <span className="lt-set-version-value">{workspace?.bundled_kit_version || releases?.[0]?.version || "—"}</span>
          <span className="lt-dim">in this app</span>
        </div>
      </div>

      {status && (
        <div className={`lt-set-kitstatus lt-set-kitstatus--${status.tone}`} role="status">
          <Icon name={status.tone === "good" ? "check_circle" : status.tone === "warn" ? "warning" : "help"} size={15} />
          <span>{status.hint}</span>
        </div>
      )}

      <SettingsSection
        icon="history"
        title="Kit history"
        purpose={
          missing.length > 0 ? (
            <>
              This project misses <b>{missing.length}</b> {missing.length === 1 ? "release" : "releases"} of the kit, with {missingChanges} {missingChanges === 1 ? "change" : "changes"}. They are open below.
            </>
          ) : (
            "The releases of the kit that this app bundles, newest first."
          )
        }
      >
        {releases === null ? (
          <Skeleton lines={4} label="Loading the kit history" />
        ) : historyError ? (
          <p role="alert" className="lt-set-error">
            The kit history could not be read: {historyError}
          </p>
        ) : releases.length === 0 ? (
          <EmptyState compact title="No kit history" hint="The bundled kit has no CHANGELOG.md." />
        ) : (
          <ol className="lt-set-timeline" aria-label={`Kit history: ${releases.length} releases${missing.length > 0 ? `, ${missing.length} not in this project` : ""}`}>
            {releases.map((release) => {
              const place = releaseState(release, projectVersion);
              return (
                <li key={release.version} className={`lt-set-release lt-set-release--${place}`}>
                  <span className="lt-set-release-dot" aria-hidden="true" />
                  <details open={place !== "past"}>
                    <summary>
                      <span className="lt-set-release-version">{release.version}</span>
                      {release.date && <time dateTime={release.date}>{release.date}</time>}
                      <span className={`lt-set-release-tag lt-set-release-tag--${place}`}>{STATE_TEXT[place]}</span>
                      <span className="lt-dim">
                        {release.changes.length} {release.changes.length === 1 ? "change" : "changes"}
                      </span>
                    </summary>
                    <ul className="lt-set-changes">
                      {release.changes.map((change, index) => (
                        <li key={index}>
                          <MarkdownRenderer inline content={change.replace(/\s*\((#\d+(?:,\s*#\d+)*)\)\s*\.?$/, ".")} />
                          {changeIssues(change).map((issue) => (
                            <span key={issue} className="lt-set-issue">
                              #{issue}
                            </span>
                          ))}
                        </li>
                      ))}
                    </ul>
                  </details>
                </li>
              );
            })}
          </ol>
        )}
      </SettingsSection>
    </div>
  );
}
