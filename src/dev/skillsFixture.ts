// Sample data for the Skills page in `?mock`. `?mock&skills=empty` shows the empty page.
import type { LogEntry, Skill } from "../types";

const skill = (id: string, file: string, title: string, extra: Partial<Skill>): Skill => ({
  id,
  title,
  status: "active",
  kind: "verification",
  risk: "low",
  applies_to: [],
  commands: [],
  tags: [],
  body: "",
  path: `.lmbrain-lite/skills/${file}.md`,
  updated: "2026-11-02",
  malformed: false,
  ...extra,
});

const body = (title: string, purpose: string, steps: string[], output: string) =>
  [`# ${title}`, "", "## Purpose", "", purpose, "", "## When to use", "", "Before you set a task to done.", "", "## Procedure", "", ...steps.map((step, index) => `${index + 1}. ${step}`), "", "## Expected output", "", output, "", "## Failure handling", "", "Stop. Record the failure in the log and set the task to blocked with the reason."].join("\n");

export function skillsFixture(): Skill[] {
  if (new URLSearchParams(window.location.search).get("skills") === "empty") return [];
  return [
    skill("SKILL-001", "run-tests", "Run the test suite", {
      applies_to: ["all"],
      commands: ["pnpm test:db:up", "pnpm test", "pnpm test:db:down"],
      tags: ["tests", "ci"],
      body: body("Run the test suite", "Run the unit and the integration tests with a local database.", ["Start the test database with `pnpm test:db:up`.", "Run `pnpm test`. All suites must pass.", "Stop the database with `pnpm test:db:down`."], "The summary line shows 0 failed."),
    }),
    skill("SKILL-002", "release-checklist", "Release a new version", {
      kind: "release",
      risk: "high",
      applies_to: ["main", "release/*"],
      commands: ["pnpm version minor", "git push --follow-tags", "gh release create --generate-notes"],
      tags: ["release"],
      body: body("Release a new version", "Make a tagged release from main.", ["Make sure that **main** is green on CI.", "Bump the version with `pnpm version minor`.", "Push the commit and the tag.", "Make the GitHub release with the generated notes."], "A new tag and a draft release on GitHub."),
      updated: "2026-10-21",
    }),
    skill("SKILL-003", "check-migration", "Check a database migration", {
      kind: "migration",
      risk: "medium",
      applies_to: ["db/migrations/**"],
      commands: ["pnpm db:migrate --dry-run", "pnpm db:diff"],
      tags: ["database"],
      body: body("Check a database migration", "Check that a migration applies and can be rolled back.", ["Run the migration in dry-run mode.", "Compare the schema with `pnpm db:diff`.", "Roll back, then apply again."], "No diff after the second apply."),
    }),
    skill("SKILL-004", "smoke-ui", "Smoke test the UI in the dev mock", {
      kind: "verification",
      risk: "low",
      applies_to: ["src/components/**"],
      commands: ["pnpm dev", "open http://localhost:5173/?mock"],
      tags: ["ui"],
      body: body("Smoke test the UI in the dev mock", "Open each page of the app with the sample data.", ["Start the dev server.", "Open the app with `?mock` and visit each page.", "Turn Background motion off and visit the pages again."], "No console error. No animation runs with motion off."),
    }),
    skill("SKILL-005", "investigate-flaky", "Investigate a flaky test", {
      kind: "diagnosis",
      risk: "medium",
      status: "draft",
      commands: ["pnpm vitest run --repeat 20 <file>"],
      body: body("Investigate a flaky test", "Find why a test fails only sometimes.", ["Run the test 20 times.", "Look for the clock, the order of the tests, and the network."], "A cause, or a note that the failure did not repeat."),
      updated: null,
    }),
    skill("SKILL-006", "old-deploy", "Deploy to the old staging server", {
      kind: "release",
      risk: null,
      status: "retired",
      body: "",
      malformed: true,
      updated: "2025-12-01",
    }),
  ];
}

export const skillsLogFixture: LogEntry[] = [
  { timestamp: "2026-11-09T22:40", by: "lead", target: "M-07/T-03", kind: "verify", message: "Ran SKILL-001 run-tests: 375 passed, 0 failed." },
  { timestamp: "2026-11-09T18:05", by: "sub:tests", target: "M-07/T-02", kind: "verify", message: "Used SKILL-004 on the Design page. No console error." },
  { timestamp: "2026-11-08T11:30", by: "lead", target: "M-06", kind: "note", message: "Followed run-tests before the close of M-06." },
  { timestamp: "2026-10-21T16:00", by: "lead", target: "M-05", kind: "release", message: "Released 0.9.0 with SKILL-002." },
];
