import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import type { WikiDocument, WikiPage, WikiTree } from "../types";
import { WikiView } from "../components/Wiki/WikiView";
import { TooltipLayer } from "../components/Viz";
import { documentForLink, filterTree, indexDocuments, lastChange, linkHeading, mostLinked, recentFade, visibleRows } from "../components/Wiki/model";
import { headingSlug, markdownOutline } from "../lib/headings";
import { preprocessWikilinksToMarkdown } from "../lib/remark-wikilinks";
import { renderWithWorkspace } from "../test/testUtils";

const mocks = vi.hoisted(() => ({
  getWikiTree: vi.fn(),
  getWikiPage: vi.fn(),
  getWikiOverview: vi.fn(),
}));

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../lib/commands", () => ({
  getWikiTree: mocks.getWikiTree,
  getWikiPage: mocks.getWikiPage,
  getWikiOverview: mocks.getWikiOverview,
}));

const page = (name: string, content: string): WikiPage => ({
  path: `C:/workspace/.lmbrain-lite/knowledge/${name}.md`,
  name,
  content_html: content,
  frontmatter: {},
  wikilinks: [],
  backlinks: [],
  updated: null,
  word_count: content.split(/\s+/).length,
});

const PAGES: Record<string, WikiPage> = {
  source: page("source", "See [[EXISTING]] and [[MISSING]].\n\n## First part\n\nText.\n\n## Second part\n\nMore [[EXISTING#Deep heading]]."),
  EXISTING: page("EXISTING", "Existing target.\n\n## Deep heading\n\nDeep text."),
};

const file = (name: string, folder = "knowledge") => ({ name, path: `.lmbrain-lite/${folder}/${name}.md`, kind: "file" as const, count: null, children: [] });

const TREE: WikiTree = {
  root: {
    name: ".lmbrain-lite",
    path: ".lmbrain-lite",
    kind: "folder",
    count: 3,
    children: [
      {
        name: "knowledge",
        path: ".lmbrain-lite/knowledge",
        kind: "knowledge",
        count: 3,
        children: [
          file("source"),
          file("EXISTING"),
          { name: "deep_folder", path: ".lmbrain-lite/knowledge/deep_folder", kind: "folder", count: 1, children: [file("deep_file", "knowledge/deep_folder")] },
        ],
      },
      { name: "PROJECT", path: ".lmbrain-lite/PROJECT.md", kind: "file", count: null, children: [] },
    ],
  },
};

const pad = (value: number) => String(value).padStart(2, "0");
const ago = (minutes: number) => {
  const at = new Date(Date.now() - minutes * 60_000);
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}T${pad(at.getHours())}:${pad(at.getMinutes())}`;
};

const doc = (name: string, extra: Partial<WikiDocument> = {}): WikiDocument => ({
  path: `.lmbrain-lite/knowledge/${name}.md`,
  name,
  folder: "knowledge",
  modified: ago(60 * 48),
  changed_by: null,
  changed_at: null,
  excerpt: `Excerpt of ${name}.`,
  words: 100,
  links: [],
  backlinks: [],
  ...extra,
});

const DOCUMENTS: WikiDocument[] = [
  doc("source", { modified: ago(30), changed_by: "lead", changed_at: ago(30), links: ["EXISTING", "MISSING"] }),
  doc("EXISTING", { backlinks: [{ source: ".lmbrain-lite/knowledge/source.md", source_name: "source", sentence: "See EXISTING and MISSING." }] }),
];

const WORKSPACE = {
  path: "C:/workspace", name: "workspace", kit_version: "1.0.0", project_kit_version: "1.0.0", bundled_kit_version: "1.0.0", bundled_kit_path: "", kit_migration_status: "up-to-date" as const,
  standard_project: null, health: "ok" as const, diagnostics: [], branch: null, is_clean: null, milestone_count: 0, task_count: 0, active_milestone: null,
};

async function renderWiki(documents: WikiDocument[] = DOCUMENTS) {
  mocks.getWikiOverview.mockResolvedValue({ documents });
  const view = renderWithWorkspace(
    <>
      <WikiView />
      <TooltipLayer />
    </>,
    { state: { currentWorkspace: WORKSPACE, wikiTree: TREE } },
  );
  // The overview arrives after the first render; the links of an open page render again then.
  await waitFor(() => expect(screen.queryByText("Loading the wiki")).toBeNull());
  return view;
}

const item = (name: string) => screen.getByRole("treeitem", { name: new RegExp(`^${name}`) });

describe("Wiki (#41)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.getWikiTree.mockResolvedValue(TREE);
    mocks.getWikiPage.mockImplementation(async (path: string) => {
      const name = path.split("/").pop()!.replace(/\.md$/, "");
      const found = PAGES[name];
      if (!found) throw new Error(`Unexpected page request: ${path}`);
      return found;
    });
  });

  it("shows a landing page with the recent changes and the most linked documents", async () => {
    await renderWiki();
    const recent = await screen.findByRole("region", { name: "Recently changed" });
    expect(within(recent).getAllByRole("button").map((card) => card.textContent)).toEqual([expect.stringContaining("source"), expect.stringContaining("EXISTING")]);
    // The fixture times are made at import: under load a minute can pass before the render.
    expect(within(recent).getByText(/changed 3[01] min ago/)).toBeDefined();
    expect(within(recent).getByText("lead")).toBeDefined();
    const linked = screen.getByRole("region", { name: "Most linked" });
    expect(within(linked).getByRole("img", { name: /^EXISTING: 1 backlinks/ })).toBeDefined();
    fireEvent.click(within(recent).getAllByRole("button")[1]!);
    await waitFor(() => expect(mocks.getWikiPage).toHaveBeenCalledWith("C:/workspace/.lmbrain-lite/knowledge/EXISTING.md"));
  });

  it("explains the empty wiki", async () => {
    await renderWiki([]);
    expect(await screen.findByText("The wiki is empty")).toBeDefined();
  });

  it("uses the tree, not the outgoing links, to tell existing and missing targets apart", async () => {
    await renderWiki();
    fireEvent.click(item("knowledge"));
    fireEvent.click(item("source"));
    const existing = await screen.findByRole("button", { name: "Navigate to EXISTING" });
    const missing = screen.getByTitle("Unresolved link: MISSING");
    expect(existing.getAttribute("tabindex")).toBe("0");
    expect(missing.getAttribute("role")).toBeNull();
    expect(missing).toHaveClass("lt-wikilink-missing");

    fireEvent.click(missing);
    expect(mocks.getWikiPage).toHaveBeenCalledTimes(1);
    fireEvent.click(existing);
    await waitFor(() => expect(mocks.getWikiPage).toHaveBeenCalledWith("C:/workspace/.lmbrain-lite/knowledge/EXISTING.md"));
  });

  it("reads a document with an outline, the backlinks with their sentence, and a link preview on focus", async () => {
    await renderWiki();
    fireEvent.click(item("knowledge"));
    fireEvent.click(item("EXISTING"));
    const outline = await screen.findByRole("navigation", { name: "Outline" });
    expect(within(outline).getByRole("link", { name: "Deep heading" })).toHaveAttribute("href", `#${headingSlug("Deep heading")}`);
    expect(document.getElementById(headingSlug("Deep heading"))).not.toBeNull();
    const backlinks = screen.getByRole("region", { name: "Backlinks" });
    expect(within(backlinks).getByText("See EXISTING and MISSING.")).toBeDefined();

    fireEvent.click(within(backlinks).getByRole("button", { name: /source/ }));
    const link = await screen.findByRole("button", { name: "Navigate to EXISTING" });
    // The preview comes from the document index, which loads after the page.
    // A focus before the index is ready shows nothing, so focus again until
    // the preview shows. A slow CI runner needs more than the default second.
    await waitFor(
      () => {
        fireEvent.focus(link);
        expect(screen.getByRole("tooltip")).toHaveTextContent("Excerpt of EXISTING.");
      },
      { timeout: 5000 },
    );
    fireEvent.blur(link);
    await waitFor(() => expect(screen.getByRole("tooltip")).not.toHaveTextContent("Excerpt of EXISTING."), { timeout: 5000 });
  }, 15000);

  it("opens a [[page#heading]] link at the page", async () => {
    await renderWiki();
    fireEvent.click(item("knowledge"));
    fireEvent.click(item("source"));
    const anchored = await screen.findByRole("button", { name: "Navigate to EXISTING#Deep heading" });
    expect(anchored).toHaveTextContent("EXISTING › Deep heading");
    fireEvent.click(anchored);
    await waitFor(() => expect(screen.getByRole("heading", { level: 1, name: "EXISTING" })).toBeDefined());
  });

  it("filters the tree as the operator types", async () => {
    await renderWiki();
    fireEvent.change(screen.getByRole("searchbox", { name: "Filter the documents" }), { target: { value: "deep" } });
    expect(item("deep_file")).toBeDefined();
    expect(screen.queryByRole("treeitem", { name: /^source/ })).toBeNull();
    fireEvent.change(screen.getByRole("searchbox", { name: "Filter the documents" }), { target: { value: "nothing-like-this" } });
    expect(screen.getByText('Nothing matches "nothing-like-this".')).toBeDefined();
  });

  it("opens and closes folders with the mouse and the keyboard", async () => {
    await renderWiki();
    const knowledge = item("knowledge");
    expect(knowledge).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByRole("treeitem", { name: /^deep_folder/ })).toBeNull();

    fireEvent.keyDown(knowledge, { key: "ArrowRight" });
    expect(knowledge).toHaveAttribute("aria-expanded", "true");
    fireEvent.keyDown(knowledge, { key: "ArrowRight" });
    expect(item("source")).toHaveFocus();
    fireEvent.keyDown(item("source"), { key: "ArrowDown" });
    fireEvent.keyDown(item("EXISTING"), { key: "ArrowDown" });
    const deep = item("deep_folder");
    expect(deep).toHaveFocus();
    fireEvent.click(deep);
    expect(deep).toHaveAttribute("aria-expanded", "true");
    expect(item("deep_file")).toBeDefined();
    fireEvent.keyDown(deep, { key: "ArrowLeft" });
    expect(deep).toHaveAttribute("aria-expanded", "false");
    fireEvent.keyDown(deep, { key: "ArrowLeft" });
    expect(item("knowledge")).toHaveFocus();
    fireEvent.keyDown(item("knowledge"), { key: "End" });
    expect(item("PROJECT")).toHaveFocus();
  });

  it("marks the files changed in the last day", async () => {
    await renderWiki();
    await waitFor(() => expect(mocks.getWikiOverview).toHaveBeenCalled());
    fireEvent.click(item("knowledge"));
    await waitFor(() => expect(within(item("source")).getByLabelText("changed in the last day")).toBeDefined());
    expect(within(item("EXISTING")).queryByLabelText("changed in the last day")).toBeNull();
  });
});

describe("Wiki model", () => {
  it("finds documents by link, splits the heading and orders by backlinks", () => {
    const index = indexDocuments(DOCUMENTS);
    expect(documentForLink(index, "existing#Deep heading")?.name).toBe("EXISTING");
    expect(documentForLink(index, "missing")).toBeNull();
    expect(linkHeading("a#Deep heading")).toBe("Deep heading");
    expect(linkHeading("a")).toBeNull();
    expect(mostLinked(DOCUMENTS).map((d) => d.name)).toEqual(["EXISTING"]);
  });

  it("prefers the log for the last change when it is as new as the file", () => {
    expect(lastChange(doc("a", { modified: "2026-09-04T10:00", changed_at: "2026-09-04T10:00", changed_by: "lead" }))).toEqual({ at: "2026-09-04T10:00", by: "lead" });
    expect(lastChange(doc("a", { modified: "2026-09-05T10:00", changed_at: "2026-09-04T10:00", changed_by: "lead" }))).toEqual({ at: "2026-09-05T10:00", by: null });
  });

  it("fades the recent dot over a day", () => {
    const now = new Date(2026, 8, 4, 12, 0);
    expect(recentFade("2026-09-04T12:00", now)).toBe(1);
    expect(recentFade("2026-09-04T00:00", now)).toBeCloseTo(0.5);
    expect(recentFade("2026-09-03T11:00", now)).toBe(0);
    expect(recentFade(null, now)).toBe(0);
  });

  it("filters the tree and lists the visible rows", () => {
    const filtered = filterTree(TREE.root, "deep")!;
    expect(visibleRows(filtered, () => true).map((row) => [row.node.name, row.level])).toEqual([["knowledge", 1], ["deep_folder", 2], ["deep_file", 3]]);
    expect(filterTree(TREE.root, "zzz")).toBeNull();
    expect(visibleRows(TREE.root, () => false).map((row) => row.node.name)).toEqual(["knowledge", "PROJECT"]);
  });

  it("builds the outline outside code blocks with the rendered text", () => {
    expect(markdownOutline("## One\n```\n## Not a heading\n```\n### Two [[glossary|terms]]\n# Title")).toEqual([
      { id: "h-one", text: "One", level: 2 },
      { id: "h-two-terms", text: "Two terms", level: 3 },
    ]);
    expect(preprocessWikilinksToMarkdown("[[a#b]]")).toBe("[a › b](#wikilink:a%23b)");
  });
});
