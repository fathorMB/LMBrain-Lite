export function getMigrationStatusLabelAndColor(status: string | undefined): { label: string; color: string } {
  switch (status) {
    case "up-to-date":
      return { label: "Up to date", color: "var(--good)" };
    case "migration-available":
      return { label: "Migration available", color: "var(--warn)" };
    case "project-newer-than-app":
      return { label: "Project newer than app", color: "var(--crit)" };
    case "unknown-project-version":
      return { label: "Unknown project version", color: "var(--faint)" };
    case "unknown-bundled-version":
      return { label: "Unknown bundled version", color: "var(--faint)" };
    case "migration-guidance-missing":
      return { label: "Guidance missing", color: "var(--warn)" };
    default:
      return { label: "—", color: "var(--faint)" };
  }
}
