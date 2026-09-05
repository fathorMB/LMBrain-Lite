import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor } from "@testing-library/react";
import type { WikiPage, WikiTree } from "../types";
import { WikiView } from "../components/Wiki/WikiView";
import { renderWithWorkspace } from "../test/testUtils";

const mocks = vi.hoisted(() => ({
  getWikiTree: vi.fn(),
  getWikilinkIndex: vi.fn(),
  getWikiPage: vi.fn(),
}));

vi.mock("../lib/commands", () => ({
  getWikiTree: mocks.getWikiTree,
  getWikilinkIndex: mocks.getWikilinkIndex,
  getWikiPage: mocks.getWikiPage,
}));

const sourcePage: WikiPage = {
  path: ".lmbrain/knowledge/source.md",
  name: "source",
  content_html: "See [[EXISTING]] and [[MISSING]].",
  frontmatter: {},
  wikilinks: ["EXISTING", "MISSING"],
  backlinks: [],
  updated: null,
  word_count: 4,
};

const existingPage: WikiPage = {
  path: ".lmbrain/knowledge/EXISTING.md",
  name: "EXISTING",
  content_html: "Existing target.",
  frontmatter: {},
  wikilinks: [],
  backlinks: [],
  updated: null,
  word_count: 2,
};

const wikiTree: WikiTree = {
  root: {
    name: ".lmbrain",
    path: ".lmbrain",
    kind: "folder",
    count: 2,
    children: [
      {
        name: "knowledge",
        path: ".lmbrain/knowledge",
        kind: "knowledge",
        count: 2,
        children: [
          {
            name: "source",
            path: ".lmbrain/knowledge/source.md",
            kind: "file",
            count: null,
            children: [],
          },
          {
            name: "EXISTING",
            path: ".lmbrain/knowledge/EXISTING.md",
            kind: "file",
            count: null,
            children: [],
          },
        ],
      },
    ],
  },
};

describe("WikiView link-resolution integration", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.getWikiTree.mockResolvedValue(wikiTree);
    // Both keys are present: this recreates the former defect exactly.
    mocks.getWikilinkIndex.mockResolvedValue({
      existing: ["knowledge/source.md"],
      missing: ["knowledge/source.md"],
    });
    mocks.getWikiPage.mockImplementation(async (path: string) => {
      if (path.endsWith("source.md")) return sourcePage;
      if (path.endsWith("EXISTING.md")) return existingPage;
      throw new Error(`Unexpected page request: ${path}`);
    });
  });

  it("uses the WikiTree—not outbound-link keys—to distinguish existing and missing targets", async () => {
    renderWithWorkspace(<WikiView />, {
      state: {
        currentWorkspace: {
          path: "C:/workspace",
          name: "workspace",
          kit_version: "1.0.0",
          project_kit_version: "1.0.0",
          bundled_kit_version: "2.2.7",
          bundled_kit_path: "C:/app/kit/.lmbrain",
          kit_migration_status: "migration-available",
          standard_project: null,
          health: "ok",
          diagnostics: [],
          branch: null,
          is_clean: null,
          spec_count: 0,
          debt_count: 0,
          task_count: 0,
          decision_count: 0,
          agent_count: 0,
        },
        wikiTree,
      },
    });

    await waitFor(() => expect(mocks.getWikiTree).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByText("knowledge"));
    fireEvent.click(screen.getByText("source"));

    const existing = await screen.findByTitle("Navigate to EXISTING");
    const missing = screen.getByTitle("Unresolved link: MISSING");

    expect(existing.getAttribute("role")).toBe("button");
    expect(existing.getAttribute("tabindex")).toBe("0");
    expect(missing.getAttribute("role")).toBeNull();
    expect(missing.getAttribute("tabindex")).toBeNull();
    expect(missing).toHaveClass("lt-wikilink-missing");

    fireEvent.click(missing);
    expect(mocks.getWikiPage).toHaveBeenCalledTimes(1);

    fireEvent.click(existing);
    await waitFor(() =>
      expect(mocks.getWikiPage).toHaveBeenCalledWith(
        "C:/workspace/.lmbrain/knowledge/EXISTING.md"
      )
    );
  });
});

describe("WikiView collapsible folders", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.getWikiTree.mockResolvedValue(wikiTree);
    mocks.getWikilinkIndex.mockResolvedValue({});
    mocks.getWikiPage.mockResolvedValue(sourcePage);
  });

  it("handles folder collapse and expand", async () => {
    const customWikiTree: WikiTree = {
      root: {
        name: ".lmbrain",
        path: ".lmbrain",
        kind: "folder",
        count: 1,
        children: [
          {
            name: "knowledge",
            path: ".lmbrain/knowledge",
            kind: "knowledge",
            count: 1,
            children: [
              {
                name: "deep_folder",
                path: ".lmbrain/knowledge/deep_folder",
                kind: "folder",
                count: 1,
                children: [
                  {
                    name: "deep_file",
                    path: ".lmbrain/knowledge/deep_folder/deep_file.md",
                    kind: "file",
                    count: null,
                    children: [],
                  },
                ],
              },
            ],
          },
        ],
      },
    };
    mocks.getWikiTree.mockResolvedValue(customWikiTree);

    renderWithWorkspace(<WikiView />, {
      state: {
        wikiTree: customWikiTree,
      },
    });

    await waitFor(() => expect(mocks.getWikiTree).toHaveBeenCalledTimes(1));

    // Top-level content sections are collapsed by default while the root is expanded.
    expect(screen.queryByText("deep_folder")).toBeNull();
    expect(screen.queryByText("deep_file")).toBeNull();

    const rootRow = screen.getAllByText(".lmbrain")
      .map((element) => element.closest("[role='button']"))
      .find(Boolean);
    expect(rootRow?.getAttribute("aria-expanded")).toBe("true");

    const knowledgeRow = screen.getByText("knowledge").closest("[role='button']");
    expect(knowledgeRow).not.toBeNull();
    expect(knowledgeRow?.getAttribute("aria-expanded")).toBe("false");

    fireEvent.click(screen.getByText("knowledge"));
    expect(knowledgeRow?.getAttribute("aria-expanded")).toBe("true");

    // Verify accessibility attributes on 'deep_folder'
    const deepFolderRow = screen.getByText("deep_folder").closest("[role='button']");
    expect(deepFolderRow).not.toBeNull();
    expect(deepFolderRow?.getAttribute("aria-expanded")).toBe("false");
    expect(deepFolderRow?.getAttribute("tabindex")).toBe("0");

    // Click to expand
    fireEvent.click(screen.getByText("deep_folder"));
    expect(deepFolderRow?.getAttribute("aria-expanded")).toBe("true");

    // 'deep_file' should now be visible
    expect(screen.getByText("deep_file")).not.toBeNull();

    // Click to collapse again
    fireEvent.click(screen.getByText("deep_folder"));
    expect(deepFolderRow?.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("deep_file")).toBeNull();
  });
});
