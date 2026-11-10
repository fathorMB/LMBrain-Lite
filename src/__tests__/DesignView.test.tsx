import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { DesignView } from "../components/Design/DesignView";
import { canToggleTheme, changedLabel, comparePartner, entryFile, frameScale, groupCounts, matchesQuery, sortMockups, themeFor } from "../components/Design/model";
import { designPreviewUrl } from "../lib/designPreview";
import * as commands from "../lib/commands";
import { renderWithWorkspace } from "../test/testUtils";
import type { DesignMockup, DesignMockupDetails } from "../types";

vi.mock("../lib/commands", () => ({
  getDesignMockups: vi.fn(),
  getDesignMockupDetails: vi.fn(),
}));

function mockup(id: string, extra: Partial<DesignMockup> = {}): DesignMockup {
  return {
    id,
    name: id,
    path: `.lmbrain-lite/design/${id}`,
    entry_path: `.lmbrain-lite/design/${id}/index.html`,
    kind: "package",
    modified: null,
    modified_at: "2026-11-09T10:00:00+01:00",
    size: 2048,
    file_count: 3,
    summary: null,
    manifest_title: null,
    manifest_description: null,
    group: null,
    themes: [],
    has_manifest: false,
    has_readme: false,
    ...extra,
  };
}

const CHECKOUT_A = mockup("checkout-a", { manifest_title: "Checkout A", manifest_description: "Summary next to the form.", group: "checkout", themes: ["light", "dark"], has_manifest: true, has_readme: true });
const CHECKOUT_B = mockup("checkout-b", { manifest_title: "Checkout B", group: "checkout", modified_at: "2026-11-08T10:00:00+01:00" });
const PRICING = mockup("pricing", { path: ".lmbrain-lite/design/pricing.html", entry_path: ".lmbrain-lite/design/pricing.html", kind: "html-file", modified_at: null, file_count: 1 });

const DETAILS: DesignMockupDetails = {
  path: CHECKOUT_A.path,
  manifest: '{\n  "title": "Checkout A"\n}',
  manifest_valid: true,
  readme: "# Checkout A\n\nThe **first** variant.",
  files: [
    { path: "index.html", size: 1200 },
    { path: "style.css", size: 900 },
  ],
  files_truncated: false,
};

const fetchOk = vi.fn(async () => ({ ok: true }));

describe("Design (#46)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.stubGlobal("fetch", fetchOk);
    vi.mocked(commands.getDesignMockupDetails).mockResolvedValue(DETAILS);
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("shows how the lead adds a mockup when there is none", async () => {
    vi.mocked(commands.getDesignMockups).mockResolvedValue([]);
    renderWithWorkspace(<DesignView />);
    expect(await screen.findByText("No design mockups yet")).toBeDefined();
    expect(screen.getAllByText(".lmbrain-lite/design/").length).toBeGreaterThan(0);
    expect(screen.getByText("index.html")).toBeDefined();
    expect(screen.getByText("manifest.json")).toBeDefined();
  });

  it("shows a load error, not the empty page, when the scan fails", async () => {
    vi.mocked(commands.getDesignMockups).mockRejectedValue(new Error("The design directory could not be read."));
    renderWithWorkspace(<DesignView />);
    expect(await screen.findByText("The design mockups could not be loaded")).toBeDefined();
    expect(screen.getByText("The design directory could not be read.")).toBeDefined();
    expect(screen.queryByText("No design mockups yet")).toBeNull();
  });

  it("lists the mockups as cards, newest first, with the manifest data", async () => {
    vi.mocked(commands.getDesignMockups).mockResolvedValue([PRICING, CHECKOUT_B, CHECKOUT_A]);
    renderWithWorkspace(<DesignView />);
    const grid = await screen.findByLabelText("3 mockups");
    const titles = within(grid)
      .getAllByRole("button", { name: /^Open / })
      .map((button) => button.textContent);
    expect(titles).toEqual(["Checkout A", "Checkout B", "pricing"]);
    expect(screen.getByText("Summary next to the form.")).toBeDefined();
    expect(screen.getAllByText("checkout").length).toBeGreaterThan(0);
    expect(screen.getByRole("button", { name: "Open Checkout A, entry index.html" })).toBeDefined();
  });

  it("filters by text and by group", async () => {
    vi.mocked(commands.getDesignMockups).mockResolvedValue([CHECKOUT_A, CHECKOUT_B, PRICING]);
    renderWithWorkspace(<DesignView />);
    await screen.findByLabelText("3 mockups");
    fireEvent.change(screen.getByLabelText("Search the mockups"), { target: { value: "pricing" } });
    expect(screen.getByLabelText("1 mockups")).toBeDefined();
    fireEvent.change(screen.getByLabelText("Search the mockups"), { target: { value: "nothing" } });
    expect(screen.getByText("No mockups match")).toBeDefined();
    fireEvent.change(screen.getByLabelText("Search the mockups"), { target: { value: "" } });
    fireEvent.click(screen.getByRole("button", { name: /^checkout/ }));
    expect(screen.getByLabelText("2 mockups")).toBeDefined();
  });

  it("opens a mockup in a device frame with the metadata panel", async () => {
    vi.mocked(commands.getDesignMockups).mockResolvedValue([CHECKOUT_A, CHECKOUT_B]);
    renderWithWorkspace(<DesignView />);
    fireEvent.click(await screen.findByRole("button", { name: /Open Checkout A/ }));

    const frame = screen.getByTitle("Design mockup preview");
    expect(frame.getAttribute("src")).toBe(designPreviewUrl(CHECKOUT_A.entry_path));
    expect(frame.getAttribute("sandbox")).toContain("allow-scripts");
    expect(screen.getByRole("figure", { name: /Checkout A, Desktop 1440 × 900/ })).toBeDefined();

    fireEvent.click(screen.getByRole("button", { name: "Mobile" }));
    expect(screen.getByRole("figure", { name: /Mobile 390 × 844/ })).toBeDefined();
    fireEvent.click(screen.getByRole("button", { name: "100%" }));
    expect(screen.getByRole("figure", { name: /, 100%$/ })).toBeDefined();

    fireEvent.click(screen.getByRole("button", { name: "Dark" }));
    expect(screen.getByTitle("Design mockup preview").getAttribute("src")).toBe(designPreviewUrl(CHECKOUT_A.entry_path, navigator.userAgent, "dark"));

    const panel = screen.getByRole("complementary", { name: "Mockup details" });
    expect(await within(panel).findByLabelText("manifest.json")).toBeDefined();
    fireEvent.click(within(panel).getByRole("tab", { name: "README" }));
    expect(within(panel).getByText("first")).toBeDefined();
    fireEvent.click(within(panel).getByRole("tab", { name: "Files · 2" }));
    expect(within(panel).getByText("style.css")).toBeDefined();
    expect(commands.getDesignMockupDetails).toHaveBeenCalledWith(CHECKOUT_A.path);

    fireEvent.keyDown(screen.getByRole("button", { name: /Gallery/ }), { key: "Escape" });
    expect(await screen.findByLabelText("2 mockups")).toBeDefined();
  });

  it("hides the theme control for a mockup without both themes", async () => {
    vi.mocked(commands.getDesignMockups).mockResolvedValue([PRICING]);
    renderWithWorkspace(<DesignView />);
    fireEvent.click(await screen.findByRole("button", { name: /Open pricing/ }));
    expect(screen.queryByRole("button", { name: "Dark" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Compare" })).toBeNull();
  });

  it("shows the preview error when the protocol handler rejects the entry", async () => {
    vi.stubGlobal("fetch", vi.fn(async () => ({ ok: false })));
    vi.mocked(commands.getDesignMockups).mockResolvedValue([CHECKOUT_A]);
    renderWithWorkspace(<DesignView />);
    fireEvent.click(await screen.findByRole("button", { name: /Open Checkout A/ }));
    expect(await screen.findByText("Preview unavailable for this design mockup.")).toBeDefined();
  });

  it("compares two picked mockups side by side and as an onion skin", async () => {
    vi.mocked(commands.getDesignMockups).mockResolvedValue([CHECKOUT_A, CHECKOUT_B, PRICING]);
    renderWithWorkspace(<DesignView />);
    await screen.findByLabelText("3 mockups");
    fireEvent.click(screen.getByRole("button", { name: "Add Checkout A to Compare" }));
    expect(screen.getByRole("button", { name: /Compare 1\/2/ }).hasAttribute("disabled")).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Add pricing to Compare" }));
    expect(screen.getByRole("button", { name: "Add Checkout B to Compare" }).hasAttribute("disabled")).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: /Compare 2\/2/ }));

    expect(screen.getByTitle("A preview: Checkout A")).toBeDefined();
    expect(screen.getByTitle("B preview: pricing")).toBeDefined();
    expect((screen.getByLabelText("Mockup B") as HTMLSelectElement).value).toBe("pricing");

    fireEvent.click(screen.getByRole("button", { name: "Swap A and B" }));
    expect((screen.getByLabelText("Mockup A") as HTMLSelectElement).value).toBe("pricing");

    fireEvent.click(screen.getByRole("button", { name: "Onion skin" }));
    const slider = screen.getByRole("slider", { name: /opacity of B/ });
    fireEvent.change(slider, { target: { value: "20" } });
    expect(slider.getAttribute("aria-valuetext")).toBe("B at 20%");
    expect((screen.getByTitle("B preview: Checkout A").parentElement as HTMLElement).style.opacity).toBe("0.2");
  });

  it("opens Compare from the viewer with the next variant of the group", async () => {
    vi.mocked(commands.getDesignMockups).mockResolvedValue([CHECKOUT_A, PRICING, CHECKOUT_B]);
    renderWithWorkspace(<DesignView />);
    fireEvent.click(await screen.findByRole("button", { name: /Open Checkout A/ }));
    fireEvent.click(screen.getByRole("button", { name: "Compare" }));
    expect(screen.getByTitle("B preview: Checkout B")).toBeDefined();
  });
});

describe("Design model", () => {
  it("scales a device frame to fit, never above 100%", () => {
    const desktop = { width: 1440, height: 900 };
    expect(frameScale(desktop, { width: 752, height: 2000 }, "fit", 32)).toBeCloseTo(0.5);
    expect(frameScale(desktop, { width: 4000, height: 4000 }, "fit")).toBe(1);
    expect(frameScale(desktop, { width: 0, height: 0 }, "fit")).toBe(0.25);
    expect(frameScale(desktop, { width: 100, height: 100 }, 0.75)).toBe(0.75);
  });

  it("picks the compare partner in the group first", () => {
    const list = [CHECKOUT_A, PRICING, CHECKOUT_B];
    expect(comparePartner(list, "checkout-a")).toBe("checkout-b");
    expect(comparePartner(list, "checkout-b")).toBe("checkout-a");
    expect(comparePartner(list, "pricing")).toBe("checkout-b");
    expect(comparePartner([PRICING], "pricing")).toBeNull();
  });

  it("forces a theme only on a mockup that supports it", () => {
    expect(themeFor(CHECKOUT_A, "dark")).toBe("dark");
    expect(themeFor(PRICING, "dark")).toBeUndefined();
    expect(themeFor(CHECKOUT_A, null)).toBeUndefined();
    expect(canToggleTheme(mockup("x", { themes: ["dark"] }))).toBe(false);
  });

  it("sorts, searches, groups and names", () => {
    expect(sortMockups([PRICING, CHECKOUT_B, CHECKOUT_A]).map((item) => item.id)).toEqual(["checkout-a", "checkout-b", "pricing"]);
    expect(matchesQuery(CHECKOUT_A, "summary")).toBe(true);
    expect(matchesQuery(CHECKOUT_A, "CHECKOUT")).toBe(true);
    expect(matchesQuery(PRICING, "checkout")).toBe(false);
    expect(groupCounts([CHECKOUT_A, CHECKOUT_B, PRICING])).toEqual([["checkout", 2]]);
    expect(entryFile(CHECKOUT_A)).toBe("index.html");
    expect(entryFile(PRICING)).toBe("pricing.html");
    expect(changedLabel(CHECKOUT_A, new Date("2026-11-09T11:00:00+01:00"))).toBe("1 h ago");
    expect(changedLabel(PRICING)).toBeNull();
  });
});

describe("designPreviewUrl", () => {
  it("uses the http bridge form on Windows", () => {
    expect(designPreviewUrl(".lmbrain\\design\\checkout-flow\\index.html", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")).toBe(
      "http://lmbrain-design.localhost/.lmbrain/design/checkout-flow/index.html"
    );
  });

  it("uses the native scheme form on Linux and macOS", () => {
    for (const ua of ["Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15"]) {
      expect(designPreviewUrl(".lmbrain/design/checkout-flow/index.html", ua)).toBe("lmbrain-design://localhost/.lmbrain/design/checkout-flow/index.html");
    }
  });

  it("puts the forced theme in the first path segment", () => {
    expect(designPreviewUrl(".lmbrain-lite/design/a b/index.html", "Windows", "dark")).toBe("http://lmbrain-design.localhost/~dark/.lmbrain-lite/design/a%20b/index.html");
  });

  it("uses the dev mock base when it is set", () => {
    window.__LMBRAIN_DESIGN_BASE__ = "/__mock-design/";
    try {
      expect(designPreviewUrl(".lmbrain-lite/design/x.html", "Windows", "light")).toBe("/__mock-design/~light/.lmbrain-lite/design/x.html");
    } finally {
      delete window.__LMBRAIN_DESIGN_BASE__;
    }
  });
});
