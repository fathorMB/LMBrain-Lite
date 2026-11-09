// Sample data for the Design page in `?mock`. The files are in
// `src/dev/designMockups/`, served by `scripts/vite-design-mock.ts`.
// `?mock&design=empty` shows the empty page, `?mock&design=error` a load error.
import type { DesignMockup, DesignMockupDetails } from "../types";

const DIR = ".lmbrain-lite/design";
const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();

const pkg = (name: string, minutes: number, extra: Partial<DesignMockup>): DesignMockup => ({
  id: name,
  name,
  path: `${DIR}/${name}`,
  entry_path: `${DIR}/${name}/index.html`,
  kind: "package",
  modified: null,
  modified_at: ago(minutes),
  size: 3200,
  file_count: 3,
  summary: null,
  manifest_title: null,
  manifest_description: null,
  group: null,
  themes: [],
  has_manifest: false,
  has_readme: false,
  ...extra,
});

const checkout = (tag: string, minutes: number, description: string, extra: Partial<DesignMockup> = {}) =>
  pkg(`checkout-${tag}`, minutes, {
    manifest_title: `Checkout — variant ${tag.toUpperCase()}`,
    manifest_description: description,
    summary: description,
    group: "checkout",
    themes: ["light", "dark"],
    has_manifest: true,
    ...extra,
  });

export function designMockupsFixture(): DesignMockup[] {
  return [
    checkout("a", 42, "One page with the payment and the order summary side by side.", { file_count: 4, size: 3398, has_readme: true }),
    checkout("b", 45, "A single column. The summary comes after the form, for small screens first."),
    checkout("c", 47, "The summary leads. The form is short and the button is large."),
    pkg("onboarding", 60 * 26, { summary: "The first screen for a new operator. It uses `data-theme` for the dark version.", themes: ["light", "dark"], file_count: 2, size: 1535, has_readme: true }),
    {
      ...pkg("pricing", 60 * 24 * 6, { size: 1420, file_count: 1 }),
      path: `${DIR}/pricing.html`,
      entry_path: `${DIR}/pricing.html`,
      kind: "html-file",
    },
    pkg("legacy-dashboard", 60 * 24 * 40, { file_count: 2, size: 764, has_manifest: true }),
    pkg("missing-entry", 60 * 24 * 3, { manifest_title: "Removed prototype", summary: "Its index.html was deleted after the scan: the viewer shows the preview error.", file_count: 0, size: 0 }),
  ];
}

const files: Record<string, DesignMockupDetails["files"]> = {
  "checkout-a": [
    { path: "README.md", size: 244 },
    { path: "index.html", size: 1145 },
    { path: "manifest.json", size: 148 },
    { path: "style.css", size: 1861 },
  ],
  onboarding: [
    { path: "README.md", size: 94 },
    { path: "index.html", size: 1441 },
  ],
  "missing-entry": [],
  "legacy-dashboard": [
    { path: "index.html", size: 705 },
    { path: "manifest.json", size: 59 },
  ],
};

export function designDetailsFixture(path: string): DesignMockupDetails {
  const mockup = designMockupsFixture().find((item) => item.path === path);
  if (!mockup) throw new Error(`Design mockup does not exist: ${path}`);
  if (mockup.kind === "html-file") {
    return { path, manifest: null, manifest_valid: false, readme: null, files: [{ path: "pricing.html", size: 1420 }], files_truncated: false };
  }
  const manifest =
    mockup.id === "legacy-dashboard"
      ? '{ title: "Legacy dashboard", description: missing quotes }\n'
      : mockup.has_manifest
        ? JSON.stringify({ title: mockup.manifest_title, description: mockup.manifest_description, group: mockup.group }, null, 2)
        : null;
  const readme =
    mockup.id === "checkout-a"
      ? "# Checkout — variant A\n\nThe lead made three variants for the decision of milestone M-07.\n\n- **A** keeps the summary next to the form on desktop.\n- The form has only four fields.\n\n| Metric | Target |\n| --- | --- |\n| Fields | 4 |\n| Steps | 2 |\n"
      : mockup.id === "onboarding"
        ? "# Onboarding\n\nThe first screen for a new operator. It uses `data-theme` for the dark version.\n"
        : null;
  return {
    path,
    manifest,
    manifest_valid: mockup.id !== "legacy-dashboard" && manifest !== null,
    readme,
    files: files[mockup.id] ?? [
      { path: "index.html", size: 1150 },
      { path: "manifest.json", size: 150 },
      { path: "style.css", size: 1860 },
    ],
    files_truncated: false,
  };
}
