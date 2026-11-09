// Dev-only Dream Journal records (#44): one for each column, confidence and
// kind of related artifact, and a malformed one.
import type { Dream } from "../types";

const DAY = 86_400_000;
const date = (daysAgo: number) => {
  const at = new Date(Date.now() - daysAgo * DAY);
  return `${at.getFullYear()}-${String(at.getMonth() + 1).padStart(2, "0")}-${String(at.getDate()).padStart(2, "0")}`;
};

function dream(id: string, title: string, extra: Partial<Dream>, rationale: string, daysAgo: number): Dream {
  return {
    id, title, status: "captured", classification: "technical-debt", confidence: "medium", area: null, related_artifacts: [],
    context_digest: `sha256:${id.toLowerCase().replace(/[^a-z0-9]/g, "")}4f1c9e`, created: date(daysAgo), updated: date(Math.max(daysAgo - 1, 0)),
    path: `.lmbrain-lite/dreams/${extra.status ?? "captured"}/${id}.md`, malformed: false,
    body: `## Grounded rationale\n\n${rationale}\n\n## Suggested disposition\n\nAsk the lead to plan a fix in the next milestone that touches this area.`,
    ...extra,
  };
}

const DREAMS: Dream[] = [
  dream("DREAM-007", "The i18n tables are copied by hand into each locale", { confidence: "high", area: "app", related_artifacts: ["app/src/i18n.ts", "app/src/i18n_de.ts", "M-02/T-07"] },
    "`app/src/i18n_de.ts` and `app/src/i18n_en.ts` have the same 140 keys, copied by hand. Two keys are missing in German. A generated table, or a test that compares the keys, stops the drift.", 1),
  dream("DREAM-006", "The inspector and the layers panel share no selection state", { classification: "design-debt", confidence: "medium", area: "app", related_artifacts: ["app/src/inspector.ts", "app/src/layers_panel.ts"] },
    "Each panel keeps its own selected id. A click in one does not move the other, which the operator noticed in [[architecture]].", 3),
  dream("DREAM-005", "Token rotation has no test for a reused family", { confidence: "low", area: "auth", related_artifacts: ["M-02", "knowledge/architecture.md"] },
    "The decision in M-02 says that a reused refresh token closes the family. No test covers that path.", 6),
  dream("DREAM-004", "Error codes are strings in three places", { status: "triaged", confidence: "high", area: "api", related_artifacts: ["app/src/dialogs.ts", "ADR-7"] },
    "`token_reused`, `token_expired` and `session_closed` are written as literal strings in the api, the web client and the dialogs.", 12),
  dream("DREAM-003", "The deploy step depends on a key that only the operator has", { status: "promoted", classification: "design-debt", confidence: "medium", area: "deploy", related_artifacts: ["M-02/T-06"] },
    "T-06 is blocked on ATLAS_STAGING_KEY. Promoted to M-06 T-02: a documented secret handover.", 20),
  dream("DREAM-002", "The locale module could be a plugin", { status: "discarded", confidence: "low", area: "app", related_artifacts: ["app/src/locale.ts"] },
    "On a second look the module is 40 lines and has one caller. Discarded: no debt.", 34),
  { ...dream("DREAM-001", "Malformed dream", { status: "unknown", classification: "unknown", confidence: "unknown" }, "", 50), malformed: true, body: "", context_digest: "" },
];

/** `?mock&dreams=empty` shows the journal of a project that never dreamed. */
export function dreamsFixture(): Dream[] {
  return new URLSearchParams(window.location.search).get("dreams") === "empty" ? [] : DREAMS;
}
