import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { buildGamedevConversionPrompt, buildMigrationPrompt } from "../lib/migrationPrompt";
import { KitMigrationCard } from "../components/Pulse/KitMigrationCard";
import { migrateKit, previewKitMigration } from "../lib/commands";
import type { KitMigrationPreview } from "../types";

/** Artifacts that exist only in LMBrain standard. An agent sent to read one of
 *  these in a Lite workspace either fails or invents it. */
const STANDARD_ONLY = ["CONTRACT.md", "QUALITY.md", "STATUS.md", "MIGRATIONS.md", "specs/", "agents/", "registry.md"];

const preview: KitMigrationPreview = {
  from_version: "0.1.1",
  to_version: "0.1.2",
  digest: "abc123",
  items: [
    { path: ".lmbrain-lite/AGENT.md", action: "update", classification: "kit-owned", description: "Replace AGENT.md" },
    { path: ".lmbrain-lite/templates/carve-out-prompt.md", action: "add", classification: "kit-owned", description: "Add it" },
  ],
  locally_modified: [],
  can_migrate: true,
  blocker_reason: null,
};

describe("migration prompt", () => {
  const base = {
    projectPath: "E:/Git/TheSandbox",
    projectVersion: "0.1.1",
    bundledVersion: "0.1.2",
    bundledKitPath: "\\\\?\\C:\\Program Files\\LMBrain Lite\\kit\\.lmbrain-lite",
  };

  it("never sends the agent to an artifact the Lite kit does not have", () => {
    for (const status of [
      "migration-available",
      "migration-guidance-missing",
      "unknown-project-version",
      "unknown-bundled-version",
      "project-newer-than-app",
    ]) {
      const prompt = buildMigrationPrompt({ ...base, status, preview });
      for (const artifact of STANDARD_ONLY) {
        expect(prompt, `${status} prompt must not mention ${artifact}`).not.toContain(artifact);
      }
    }
  });

  it("names the kit-owned files, the protected files, and writes VERSION last", () => {
    const prompt = buildMigrationPrompt({ ...base, status: "migration-available", preview });
    expect(prompt).toContain("UPGRADING.md");
    expect(prompt).toContain("CHANGELOG.md");
    expect(prompt).toContain("`.lmbrain-lite/templates/carve-out-prompt.md`");
    for (const protectedPath of ["PROJECT.md", "milestones/M-*.md", "LOG.md", "NOTE.md", "HARNESSES.json", "ROADMAP.md"]) {
      expect(prompt).toContain(protectedPath);
    }
    expect(prompt).toMatch(/VERSION.*last/s);
    expect(prompt).toContain("lite_digest");
    expect(prompt).toContain("lite_log");
  });

  it("treats the kit skills as kit-owned and the other skills as the project's (#85)", () => {
    const prompt = buildMigrationPrompt({ ...base, status: "migration-available", preview });
    expect(prompt).toContain("the kit skills in `skills/`: the skills with `source: kit`");
    expect(prompt).toContain("the runbooks under `skills/` without `source: kit`");
    expect(prompt).toContain("project skill with a different name");
  });

  it("carries the preview into the prompt so the agent knows what is at stake", () => {
    const clean = buildMigrationPrompt({ ...base, status: "migration-available", preview });
    expect(clean).toContain("2 kit-owned files");
    expect(clean).toContain("None of them carry local edits");

    const dirty = buildMigrationPrompt({
      ...base,
      status: "migration-available",
      preview: { ...preview, locally_modified: ["OPERATOR.md"] },
    });
    expect(dirty).toContain("`OPERATOR.md`");
    expect(dirty).toContain("would discard");
  });

  it("takes the file list from the preview and groups profiles/ (#87)", () => {
    const item = (path: string, action: string) => ({ path: `.lmbrain-lite/${path}`, action, classification: "kit-owned", description: path });
    const prompt = buildMigrationPrompt({
      ...base,
      status: "migration-available",
      preview: {
        ...preview,
        items: [
          item("AGENT.md", "update"),
          item(".gitignore", "update"),
          item("templates/gamedev-bootstrap-prompt.md", "add"),
          item("profiles/gamedev/GAMEDEV.md", "add"),
          item("profiles/gamedev/overlay/scenes.md", "add"),
          item("subagents", "delete"),
        ],
      },
    });
    expect(prompt).toContain("- Add: `.lmbrain-lite/templates/gamedev-bootstrap-prompt.md`, 2 files under `.lmbrain-lite/profiles/`");
    expect(prompt).toContain("- Replace: `.lmbrain-lite/AGENT.md`, `.lmbrain-lite/.gitignore`.");
    expect(prompt).toContain("- Delete: `.lmbrain-lite/subagents`.");
    expect(prompt).not.toContain("`WRITING.md`");
  });

  it("names profiles/, .gitignore and .gitattributes without a preview (#87, #108)", () => {
    const prompt = buildMigrationPrompt({ ...base, status: "migration-available", preview: null });
    expect(prompt).toContain("`.gitignore`");
    expect(prompt).toContain("`.gitattributes`");
    expect(prompt).toContain("`profiles/`");
    expect(prompt).toContain("`templates/`");
  });

  it("names the paths the kit retired, and stops on a blocked plan", () => {
    const retiring = buildMigrationPrompt({
      ...base,
      status: "migration-available",
      preview: {
        ...preview,
        items: [
          ...preview.items,
          { path: ".lmbrain-lite/subagents", action: "delete", classification: "kit-owned", description: "Delete it" },
        ],
      },
    });
    expect(retiring).toContain("retired `.lmbrain-lite/subagents`");
    expect(buildMigrationPrompt({ ...base, status: "migration-available", preview })).not.toContain("retired");

    const blocked = buildMigrationPrompt({
      ...base,
      status: "migration-available",
      preview: { ...preview, items: [], can_migrate: false, blocker_reason: "the sub-agent request SA-02 (dispatched) is still active" },
    });
    expect(blocked).toContain("SA-02 (dispatched)");
    expect(blocked).toContain("Write nothing");
    expect(blocked).not.toContain("Realign");
  });

  it("normalizes a Windows extended-length bundled path", () => {
    const prompt = buildMigrationPrompt({ ...base, status: "migration-available", preview });
    expect(prompt).toContain("C:/Program Files/LMBrain Lite/kit/.lmbrain-lite");
    expect(prompt).not.toContain("\\\\?\\");
  });

  it("tells the agent to write nothing when the project kit is newer than the app", () => {
    const prompt = buildMigrationPrompt({ ...base, projectVersion: "0.2.0", status: "project-newer-than-app", preview: null });
    expect(prompt).toContain("Write nothing");
    expect(prompt).not.toContain("Realign");
  });

  it("refuses to guess when a version cannot be read", () => {
    const prompt = buildMigrationPrompt({ ...base, projectVersion: "", status: "unknown-project-version", preview: null });
    expect(prompt).toContain("Do not repair");
    expect(prompt).toContain("until the operator confirms");
  });
});

describe("gamedev conversion prompt", () => {
  it("names the conversion sources, targets and operator controls", () => {
    const prompt = buildGamedevConversionPrompt("E:/Git/Game");
    expect(prompt).toContain("Project path: E:/Git/Game");
    expect(prompt).not.toContain("{{PROJECT_PATH}}");
    expect(prompt).toContain("version 1.2.0 or later");
    for (const text of [
      "lite_profile_set",
      "knowledge/game-design.md",
      "look/ART-DIRECTION.md",
      "look/references/",
      "look/shots.json",
      "scenes.md",
      "budgets.json",
      "look/checklist.md",
      "source of each rule",
      "Do not create a milestone or task without a source",
      "report of converted material",
    ]) {
      expect(prompt).toContain(text);
    }
  });
});

const workspace = vi.hoisted(() => ({
  state: {
    currentWorkspace: null as null | Record<string, unknown>,
  },
  showToast: vi.fn(),
  refreshWorkspaceData: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("../hooks/useWorkspace", () => ({ useWorkspace: () => workspace }));
vi.mock("../lib/commands", () => ({
  previewKitMigration: vi.fn(),
  migrateKit: vi.fn(),
}));

function setWorkspace(status: string, overrides: Record<string, unknown> = {}) {
  workspace.state.currentWorkspace = {
    path: "E:/project",
    name: "project",
    kit_version: "0.1.1",
    project_kit_version: "0.1.1",
    bundled_kit_version: "0.1.2",
    bundled_kit_path: "C:/app/kit/.lmbrain-lite",
    kit_migration_status: status,
    standard_project: null,
    ...overrides,
  };
}

describe("Pulse kit migration card", () => {
  beforeEach(() => {
    vi.mocked(previewKitMigration).mockReset().mockResolvedValue(preview);
    vi.mocked(migrateKit).mockReset();
    workspace.showToast.mockReset();
    localStorage.clear();
    Object.assign(navigator, { clipboard: { writeText: vi.fn().mockResolvedValue(undefined) } });
  });

  it("is absent when the kit is up to date", () => {
    setWorkspace("up-to-date");
    const { container } = render(<KitMigrationCard />);
    expect(container).toBeEmptyDOMElement();
  });

  it("copies the conversion prompt only for a current standard 1.2.0 kit", async () => {
    setWorkspace("up-to-date", {
      kit_version: "1.2.0",
      project_kit_version: "1.2.0",
      bundled_kit_version: "1.2.0",
      profile: "standard",
    });
    const { unmount } = render(<KitMigrationCard />);
    fireEvent.click(screen.getByRole("button", { name: /Convert to the gamedev kit/ }));
    await waitFor(() => expect(navigator.clipboard.writeText).toHaveBeenCalled());
    const copied = vi.mocked(navigator.clipboard.writeText).mock.calls[0][0];
    expect(copied).toContain("Project path: E:/project");
    expect(copied).toContain("lite_profile_set");
    expect(workspace.showToast).toHaveBeenCalledWith(expect.stringContaining("Conversion prompt copied"));
    unmount();

    setWorkspace("up-to-date", {
      kit_version: "1.2.0",
      project_kit_version: "1.2.0",
      bundled_kit_version: "1.2.0",
      profile: "gamedev",
    });
    const { container } = render(<KitMigrationCard />);
    expect(container).toBeEmptyDOMElement();
  });

  it("offers conversion after 1.2.0 and remembers a non-game project", () => {
    setWorkspace("up-to-date", {
      kit_version: "1.2.1", project_kit_version: "1.2.1", bundled_kit_version: "1.2.1", profile: "standard",
    });
    const { unmount } = render(<KitMigrationCard />);
    fireEvent.click(screen.getByRole("button", { name: "Not a game project" }));
    expect(screen.queryByRole("button", { name: /Convert to the gamedev kit/ })).toBeNull();
    unmount();
    const { container } = render(<KitMigrationCard />);
    expect(container).toBeEmptyDOMElement();
  });

  it("is absent with no workspace open", () => {
    workspace.state.currentWorkspace = null;
    const { container } = render(<KitMigrationCard />);
    expect(container).toBeEmptyDOMElement();
  });

  it("compares the versions and says what would change", async () => {
    setWorkspace("migration-available");
    render(<KitMigrationCard />);
    expect(screen.getByText("0.1.1")).toBeVisible();
    expect(screen.getByText("0.1.2")).toBeVisible();
    expect(await screen.findByText(/2 kit files would be realigned/)).toBeVisible();
    expect(screen.getByText(/None carry local edits/)).toBeVisible();
  });

  it("warns when a migration would discard local edits, and offers no one-click apply", async () => {
    setWorkspace("migration-available");
    vi.mocked(previewKitMigration).mockResolvedValue({ ...preview, locally_modified: ["OPERATOR.md"] });
    render(<KitMigrationCard />);
    expect(await screen.findByText(/1 carries local edits a migration would discard/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Migrate now" })).toBeNull();
  });

  it("withholds one-click migration when local edits cannot be ruled out", async () => {
    // A kit installed before baselines existed has none, so every difference is
    // unverified. Reporting that as "no local edits" would be a false all-clear.
    setWorkspace("migration-available");
    vi.mocked(previewKitMigration).mockResolvedValue({
      ...preview,
      items: preview.items.map((item) => ({ ...item, classification: "kit-owned-unverified" })),
    });
    render(<KitMigrationCard />);
    expect(await screen.findByText(/cannot be checked for local edits/)).toBeVisible();
    expect(screen.queryByText(/None carry local edits/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Migrate now" })).toBeNull();
    expect(screen.getByRole("button", { name: /Copy migration prompt/ })).toBeVisible();
  });

  it("says why a migration is blocked instead of offering it", async () => {
    setWorkspace("migration-available");
    vi.mocked(previewKitMigration).mockResolvedValue({
      ...preview,
      items: [],
      can_migrate: false,
      blocker_reason: "the sub-agent request SA-02 (dispatched) is still active",
    });
    render(<KitMigrationCard />);
    expect(await screen.findByText(/cannot be migrated yet: the sub-agent request SA-02/)).toBeVisible();
    expect(screen.queryByText(/would be realigned/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Migrate now" })).toBeNull();
  });

  it("copies a Lite migration prompt", async () => {
    setWorkspace("migration-available");
    render(<KitMigrationCard />);
    fireEvent.click(screen.getByRole("button", { name: /Copy migration prompt/ }));
    await waitFor(() => expect(navigator.clipboard.writeText).toHaveBeenCalled());
    const copied = vi.mocked(navigator.clipboard.writeText).mock.calls[0][0];
    expect(copied).toContain("lite_digest");
    for (const artifact of STANDARD_ONLY) expect(copied).not.toContain(artifact);
    expect(workspace.showToast).toHaveBeenCalledWith(expect.stringContaining("copied"));
  });

  it("asks for confirmation before migrating and reports the backup", async () => {
    setWorkspace("migration-available");
    vi.mocked(migrateKit).mockResolvedValue({
      previous_version: "0.1.1",
      current_version: "0.1.2",
      updated_items: [".lmbrain-lite/AGENT.md"],
      backed_up_to: ".lmbrain-lite-backup-20260905-161500",
    });
    render(<KitMigrationCard />);
    fireEvent.click(await screen.findByRole("button", { name: "Migrate now" }));
    expect(migrateKit).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Yes, migrate the kit" }));
    await waitFor(() => expect(migrateKit).toHaveBeenCalledWith("abc123", true));
    await waitFor(() =>
      expect(workspace.showToast).toHaveBeenCalledWith(expect.stringContaining(".lmbrain-lite-backup-20260905-161500")),
    );
    expect(workspace.refreshWorkspaceData).toHaveBeenCalled();
  });

  it("explains a project kit newer than the app instead of offering to migrate", () => {
    setWorkspace("project-newer-than-app");
    render(<KitMigrationCard />);
    expect(screen.getByText(/newer than the one the app bundles/)).toBeVisible();
    expect(screen.queryByRole("button", { name: "Migrate now" })).toBeNull();
    expect(previewKitMigration).not.toHaveBeenCalled();
  });
});
