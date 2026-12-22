import type { KitMigrationPreview } from "../types";
import gamedevConversionTemplate from "../../kit/.lmbrain-lite/templates/gamedev-conversion-prompt.md?raw";

/**
 * The prompt the operator hands to the agent to migrate a project's kit.
 *
 * Deliberately not adapted from LMBrain standard's. That prompt tells the agent
 * to read `CONTRACT.md`, `QUALITY.md` and `STATUS.md`, to reconcile
 * `agents/profiles/` and `agents/registry.md`, and to consult `MIGRATIONS.md`.
 * The Lite kit contains none of those, and an agent sent to read them either
 * fails or invents them. Everything below names artifacts the Lite kit really
 * has, and the file rules come from the kit's own `UPGRADING.md`.
 */

function normalizePath(path?: string | null): string {
  const trimmed = path?.trim();
  if (!trimmed) return "";
  return trimmed.replace(/^\\\\\?\\/, "").replace(/^\/\/\?\//, "").replace(/\\/g, "/");
}

/**
 * The files the kit owns; a path with a final slash is a full tree. A test in
 * `lmbrain-core/src/kit_migration.rs` compares this list with the list of the
 * migration and with `UPGRADING.md` (#87).
 */
const KIT_OWNED_PATHS = [
  "AGENT.md",
  "WRITING.md",
  "OPERATOR.md",
  "README.md",
  "UPGRADING.md",
  "CHANGELOG.md",
  ".gitignore",
  ".gitattributes",
  "templates/",
  "profiles/",
  "mcp/README.md",
  "milestones/README.md",
  "knowledge/README.md",
  "skills/README.md",
  "design/README.md",
  "reports/README.md",
  "memory/README.md",
];

const KIT_SKILLS = "in a gamedev project, the kit skills in `skills/`: the skills with `source: kit` in their frontmatter";

const PROFILES_DIR = ".lmbrain-lite/profiles/";

function code(path: string): string {
  return `\`${path}\``;
}

/** One line for each action. The files of `profiles/` become one entry, because the kit has many of them. */
function plannedFiles(preview: KitMigrationPreview): string {
  const labels: [string, string][] = [
    ["add", "Add"],
    ["update", "Replace"],
    ["delete", "Delete"],
  ];
  return labels
    .flatMap(([action, label]) => {
      const paths = preview.items.filter((item) => item.action === action).map((item) => item.path);
      const profiles = paths.filter((path) => path.startsWith(PROFILES_DIR));
      const entries = paths.filter((path) => !path.startsWith(PROFILES_DIR)).map(code);
      if (profiles.length > 0) {
        entries.push(`${profiles.length} file${profiles.length === 1 ? "" : "s"} under ${code(PROFILES_DIR)}, with its subdirectories`);
      }
      return entries.length > 0 ? [`   - ${label}: ${entries.join(", ")}.`] : [];
    })
    .join("\n");
}

function realignStep(preview?: KitMigrationPreview | null): string {
  if (!preview || preview.items.length === 0) {
    return `4. Realign only the files the kit owns. A path with a final slash is a full tree: ${KIT_OWNED_PATHS.map(code).join(", ")}; ${KIT_SKILLS}.`;
  }
  return `4. Realign only the files of the app preview:
${plannedFiles(preview)}
   Copy each file from the same path in the bundled kit. If a file is not there, its source is in \`profiles/gamedev/\` of the bundled kit: \`GAMEDEV.md\`, \`overlay/\` or \`engines/<engine>/\`. Compare \`.lmbrain-lite/profiles/\` with the bundled copy, so that no file is missing.
   The kit also owns ${KIT_SKILLS}.`;
}

const PROTECTED = [
  "`PROJECT.md`",
  "`milestones/M-*.md`",
  "`LOG.md`",
  "`NOTE.md`",
  "`HARNESSES.json`",
  "the pages under `knowledge/`",
  "the runbooks under `skills/` without `source: kit` in their frontmatter",
  "`reports/lmbrain-kit-feedback.md`",
  "`ROADMAP.md`, which is generated from the milestones",
].join(", ");

function header(projectPath: string, from: string, to: string, bundledKitPath?: string | null): string {
  const bundled = normalizePath(bundledKitPath);
  return [
    `Project path: ${projectPath}`,
    `Project kit version: ${from || "unknown"}`,
    `Bundled kit version: ${to || "unknown"}`,
    bundled ? `Bundled kit path: ${bundled}` : "",
  ]
    .filter(Boolean)
    .join("\n");
}

export function buildGamedevConversionPrompt(projectPath: string): string {
  return gamedevConversionTemplate.replace("{{PROJECT_PATH}}", projectPath).trim();
}

export interface MigrationPromptInput {
  projectPath: string;
  projectVersion: string;
  bundledVersion: string;
  status: string;
  bundledKitPath?: string | null;
  preview?: KitMigrationPreview | null;
}

export function buildMigrationPrompt({
  projectPath,
  projectVersion,
  bundledVersion,
  status,
  bundledKitPath,
  preview,
}: MigrationPromptInput): string {
  const context = header(projectPath, projectVersion, bundledVersion, bundledKitPath);

  if (status === "unknown-project-version" || status === "unknown-bundled-version") {
    return `You are the Project Lead. LMBrain Lite cannot read one of the kit versions for this project, so it cannot tell whether a migration is needed.

${context}
Status: ${status}

Diagnose it before changing anything:

1. Call \`lite_digest\` to see the project state.
2. Read \`.lmbrain-lite/VERSION\` and say what is actually in it. An empty file, a stray BOM, or a value that is not a semantic version all produce this state.
3. Read \`VERSION\` in the bundled kit at the path above, if one is given.
4. Check the git state; do not write on a dirty working tree.
5. Report what you found and what you propose. Do not repair \`VERSION\` by guessing — an incorrect version makes every later migration wrong.
6. Change nothing until the operator confirms.`;
  }

  if (status === "project-newer-than-app") {
    return `You are the Project Lead. This project's kit is newer than the kit the installed app bundles, so there is nothing to migrate — the app is behind, not the project.

${context}

1. Call \`lite_digest\` and report the project state.
2. Tell the operator to update LMBrain Lite itself; the Updates panel in Settings does this.
3. Do not downgrade \`.lmbrain-lite/\` to match the app. Write nothing.`;
  }

  if (preview && !preview.can_migrate && preview.blocker_reason) {
    return `You are the Project Lead. This project's kit is older than the kit the installed LMBrain Lite bundles, but the app cannot migrate it yet: ${preview.blocker_reason}.

${context}

1. Call \`lite_digest\` and report the project state.
2. Tell the operator what blocks the migration and what resolves it.
3. Write nothing in \`.lmbrain-lite/\` until the operator has resolved it and asks again.`;
  }

  const planned = preview?.items.length ?? 0;
  const modified = preview?.locally_modified ?? [];
  const retired = preview?.items.filter((item) => item.action === "delete").map((item) => item.path) ?? [];
  const plan = preview
    ? [
        "",
        `The app previewed ${planned} kit-owned file${planned === 1 ? "" : "s"} that differ from the bundled kit.`,
        modified.length > 0
          ? `${modified.length} of them carry local edits that a straight copy would discard: ${modified
              .map((path) => `\`${path}\``)
              .join(", ")}. Treat those as decisions for the operator, not as files to overwrite.`
          : "None of them carry local edits, so realigning them is lossless.",
        retired.length > 0
          ? `The bundled kit retired ${retired
              .map((path) => `\`${path}\``)
              .join(", ")}. Delete ${retired.length === 1 ? "it" : "them"} as part of the migration; git keeps the history.`
          : "",
      ]
        .filter((line, index) => index === 0 || line !== "")
        .join("\n")
    : "";

  return `You are the Project Lead. This project's kit is older than the kit the installed LMBrain Lite bundles, and it should be brought up to ${bundledVersion || "the bundled version"}.

${context}${plan}

Work in this order:

1. Call \`lite_digest\` first, so you know what the project is in the middle of.
2. Read \`UPGRADING.md\` and \`CHANGELOG.md\` in the bundled kit at the path above. They are the authority on what changed between ${projectVersion || "the project version"} and ${bundledVersion || "the bundled version"}. The project's own copies are the old ones.
3. Check the git state. Work on a clean tree or on a dedicated branch, so the migration can be reverted as a unit.
${realignStep(preview)}
5. Never write to ${PROTECTED}. These are the project's, not the kit's. The only exception is a missing file that step 4 tells you to add.
6. Where a kit-owned file was edited locally, do not silently overwrite it: show the operator what would be lost and let them decide. For a changed kit skill, merge the change with the operator, or move the project steps to a project skill with a different name.
7. Present the full plan and wait for the operator's confirmation before writing anything.
8. After the writes succeed, set \`.lmbrain-lite/VERSION\` to ${bundledVersion || "the bundled version"} — last, so a partially migrated kit never claims to be the new one.
9. Record what you migrated with \`lite_log\`, so the next session can see it happened.

If anything is ambiguous or looks breaking, stop and report it instead of guessing.`;
}
