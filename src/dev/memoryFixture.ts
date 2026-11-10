// Dev-only Project Memory records (#42): one for each state of the page.
import type { MemoryEncounter, ProjectMemory } from "../types";

const DAY = 86_400_000;
const iso = (daysAgo: number) => new Date(Date.now() - daysAgo * DAY).toISOString().replace(/\.\d{3}Z$/, "+00:00");

const encounter = (daysAgo: number, trigger: MemoryEncounter["trigger"], observation: string, evidence: Array<[string, string]> = [], context: string | null = null): MemoryEncounter => ({
  timestamp: iso(daysAgo),
  trigger,
  actor: trigger === "explicit" ? "lead" : "sub:explore",
  context,
  commit: "9f3c1d2e7a",
  branch: "main",
  dirty: false,
  observation,
  evidence: evidence.map(([path, note]) => ({ path, note })),
});

function memory(id: string, name: string, extra: Partial<ProjectMemory>, encounters: MemoryEncounter[]): ProjectMemory {
  const sorted = [...encounters].sort((a, b) => b.timestamp.localeCompare(a.timestamp));
  const summary = extra.summary ?? `${name} is a repository that Atlas API meets.`;
  return {
    id, schema_version: 1, name, status: "active", relationship: "dependency", repository_path: `D:\\Git\\${name}`, remote_url: `https://github.com/atlas/${name}`,
    created: sorted[sorted.length - 1]?.timestamp ?? iso(1), updated: sorted[0]?.timestamp ?? iso(1), last_seen: sorted[0]?.timestamp ?? iso(1),
    encounter_count: encounters.length, tags: [], encounters: sorted, summary, relevance: "", path: `.lmbrain-lite/memory/projects/${id}-${name}.md`,
    available: true, malformed: false,
    body: `# ${name}\n\n## Summary\n\n${summary}\n\n## What we know\n\n- The public API is stable since v2.\n- The tests run with \`pnpm test\`.\n`,
    ...extra,
  };
}

const MEMORIES: ProjectMemory[] = [
  memory(
    "MEM-001", "atlas-web",
    { relationship: "consumer", tags: ["frontend", "auth"], summary: "The web app of Atlas. It calls the login and refresh endpoints and keeps the access token in memory.", relevance: "A change to the token format breaks the web app: check its auth client first." },
    [
      encounter(2, "explicit", "The auth client retries a refresh once, then signs the user out.", [["src/auth/client.ts", "refresh and retry"], ["src/auth/session.ts", "token storage"]], "M-02/T-05"),
      encounter(9, "explicit", "Reads the error code `token_reused` to show the sign-in page.", [["src/auth/errors.ts", "error codes"]], "M-02/T-03"),
      encounter(16, "autonomous", "The e2e tests sign in with a seeded user.", [["e2e/login.spec.ts", "seeded user"]]),
      encounter(31, "explicit", "First look: Vite and React, one API client.", [["package.json", "stack"]], "M-01/T-01"),
    ],
  ),
  memory(
    "MEM-002", "fastify-session-kit",
    { relationship: "dependency", tags: ["auth"], summary: "The session library under the login flow. Atlas pins v3.", relevance: "Rotation per family comes from this library." },
    [encounter(5, "explicit", "Rotation is opt-in with `rotate: true`.", [["README.md", "options"], ["src/rotate.ts", "rotation"]], "M-02/T-05"), encounter(12, "explicit", "v3 dropped the cookie store.", [["CHANGELOG.md", "v3 notes"]])],
  ),
  memory(
    "MEM-003", "infra-terraform",
    { relationship: "tooling", tags: ["deploy"], available: false, repository_path: "E:\\Work\\infra-terraform", remote_url: "git@gitlab.com:atlas/infra-terraform.git", summary: "The infrastructure of Atlas. Staging keys live here." },
    [encounter(20, "explicit", "The staging key is a Fly secret named ATLAS_STAGING_KEY.", [["fly/staging.tf", "secrets"]], "M-02/T-06")],
  ),
  memory(
    "MEM-004", "billing-worker",
    { relationship: "sibling", tags: ["queue"], summary: "Another service of the company. It reads the users table." },
    [encounter(150, "autonomous", "Reads `users.email` directly from Postgres.", [["src/db/users.ts", "query"]]), encounter(170, "explicit", "Shares the Postgres cluster.", [["docker-compose.yml", "services"]])],
  ),
  memory(
    "MEM-005", "legacy-auth",
    { relationship: "upstream", status: "archived", tags: ["auth"], summary: "The old auth service. Atlas replaced it in M-02." },
    [encounter(60, "explicit", "Retired: Atlas owns the sessions now.", [["README.md", "deprecation note"]])],
  ),
  memory("MEM-006", "broken-record", { relationship: "other", malformed: true, summary: "", body: "" }, []),
];

/** `?mock&memory=empty` shows the page of a project with no memory yet. */
export function memoriesFixture(): ProjectMemory[] {
  return new URLSearchParams(window.location.search).get("memory") === "empty" ? [] : MEMORIES;
}
