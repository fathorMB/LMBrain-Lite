import type { KitMigrationStatus, KitRelease } from "../../types";

/** Compares two `x.y.z` versions. A part that is not a number counts as 0. */
export function compareVersions(left: string, right: string): number {
  const parts = (version: string) => version.trim().replace(/^v/, "").split(/[.+-]/).slice(0, 3).map((part) => Number.parseInt(part, 10) || 0);
  const a = parts(left);
  const b = parts(right);
  for (let index = 0; index < 3; index += 1) {
    const difference = (a[index] ?? 0) - (b[index] ?? 0);
    if (difference !== 0) return difference;
  }
  return 0;
}

export type ReleaseState = "missing" | "current" | "past";

/**
 * The place of each release against the kit of the project: `missing` is
 * newer than the project kit (the project does not have it yet), `current`
 * is the project kit, `past` is older. Without a project version, each
 * release is `past`.
 */
export function releaseState(release: KitRelease, projectVersion: string | null | undefined): ReleaseState {
  if (!projectVersion) return "past";
  const order = compareVersions(release.version, projectVersion);
  if (order > 0) return "missing";
  if (order === 0) return "current";
  return "past";
}

export function missingReleases(releases: KitRelease[], projectVersion: string | null | undefined): KitRelease[] {
  return releases.filter((release) => releaseState(release, projectVersion) === "missing");
}

export const KIT_STATUS: Record<KitMigrationStatus, { label: string; tone: "good" | "warn" | "neutral"; hint: string }> = {
  "up-to-date": { label: "Up to date", tone: "good", hint: "The project uses the kit that this app bundles." },
  "migration-available": { label: "Upgrade available", tone: "warn", hint: "The bundled kit is newer. Follow UPGRADING.md of the bundled kit, or ask the lead to do it." },
  "migration-guidance-missing": { label: "Upgrade without guide", tone: "warn", hint: "The bundled kit is newer, but it has no upgrade guide for this step." },
  "project-newer-than-app": { label: "Project is newer", tone: "warn", hint: "The project kit is newer than this app. Update the app." },
  "unknown-project-version": { label: "Unknown project kit", tone: "neutral", hint: "The project kit has no readable VERSION file." },
  "unknown-bundled-version": { label: "Unknown bundled kit", tone: "neutral", hint: "The app cannot read the version of its bundled kit." },
};

/** The issue numbers that a change names, for example `(#45)` or `(#29, #30)`. */
export function changeIssues(change: string): number[] {
  return [...change.matchAll(/#(\d+)/g)].map((match) => Number(match[1]));
}
