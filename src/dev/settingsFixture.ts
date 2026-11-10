// Sample data for Settings in `?mock`.
// `?mock&kit=current`: the project uses the bundled kit. The default is an older project kit.
// `?mock&update=current|blocked`: no update, or a check that GitHub blocked. The default has an update.
import changelog from "../../kit/.lmbrain-lite/CHANGELOG.md?raw";
import bundledVersion from "../../kit/.lmbrain-lite/VERSION?raw";
import type { HarnessStatus, HarnessUpdateResult, KitMigrationStatus, KitRelease, UpdateStatus } from "../types";

const query = () => new URLSearchParams(window.location.search);

/** The same reading as `parse_changelog` in `src-tauri/src/commands/kit_changelog.rs`. */
export function kitChangelogFixture(): KitRelease[] {
  const releases: KitRelease[] = [];
  for (const line of changelog.split(/\r?\n/)) {
    const heading = /^## (.+)$/.exec(line);
    if (heading) {
      const [version, date] = heading[1]!.split(/\s+[—–-]\s+/);
      releases.push({ version: version!.trim().replace(/^v/, ""), date: date?.trim() || null, changes: [] });
      continue;
    }
    const release = releases[releases.length - 1];
    if (!release) continue;
    const item = /^\s*[-*] (.+)$/.exec(line);
    if (item) release.changes.push(item[1]!.trim());
    else if (line.startsWith(" ") && line.trim() && release.changes.length > 0) release.changes[release.changes.length - 1] += ` ${line.trim()}`;
  }
  return releases;
}

export function kitVersionsFixture(): { project: string; bundled: string; status: KitMigrationStatus } {
  const bundled = bundledVersion.trim();
  if (query().get("kit") === "current") return { project: bundled, bundled, status: "up-to-date" };
  return { project: "0.2.2", bundled, status: "migration-available" };
}

export function updateStatusFixture(): UpdateStatus {
  const mode = query().get("update");
  const base: UpdateStatus = { current_version: "1.0.0", available_version: null, notes: null, pub_date: null, blocked_by: null, checked_at: new Date().toISOString(), check_on_launch: true };
  if (mode === "current") return base;
  if (mode === "blocked") return { ...base, blocked_by: "offline" };
  return {
    ...base,
    available_version: "1.0.1",
    pub_date: "2026-11-12T10:00:00Z",
    notes: "### Fixed\n\n- The **Repository** page reads the upstream of a detached worktree.\n- The MCP live map keeps the particle of the last call.\n\n### Changed\n\n- The kit history opens the releases that the project misses.",
  };
}

export function harnessUpdateFixture(status: HarnessStatus): HarnessUpdateResult {
  const after = { ...status, version: status.version ? status.version.replace(/(\d+)$/, (last) => String(Number(last) + 1)) : status.version, probed_at: new Date().toISOString() };
  return { host: status.host, success: true, already_current: false, before: status, after, exit_code: 0, timed_out: false, stdout: `Updated ${status.label} to ${after.version}`, stderr: "" };
}
