import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import * as commands from "../lib/commands";
import { MemoryView } from "../components/Memory/MemoryView";
import { encounterStrip, matchesFilter, remoteHost, seenAgo, staleness } from "../components/Memory/model";
import { renderWithWorkspace } from "../test/testUtils";
import type { MemoryEncounter, ProjectMemory } from "../types";

vi.mock("../lib/commands", () => ({ openMemoryEvidence: vi.fn() }));
const mocked = vi.mocked(commands);

const DAY = 86_400_000;
const iso = (daysAgo: number) => new Date(Date.now() - daysAgo * DAY).toISOString();

const encounter = (daysAgo: number, trigger: MemoryEncounter["trigger"] = "explicit"): MemoryEncounter => ({
  timestamp: iso(daysAgo), trigger, actor: "lead", context: "M-01/T-01", commit: "abcdef123", branch: "main", dirty: false, observation: `Seen ${daysAgo} days ago.`, evidence: [{ path: "README.md", note: "documents discovery" }],
});

function memory(id: string, name: string, extra: Partial<ProjectMemory> = {}): ProjectMemory {
  const encounters = extra.encounters ?? [encounter(1)];
  return {
    id, schema_version: 1, name, status: "active", relationship: "integration", repository_path: `E:/Git/${name}`, remote_url: `https://github.com/example/${name}`,
    created: iso(10), updated: iso(1), last_seen: encounters[0]?.timestamp ?? iso(1), encounter_count: encounters.length, tags: ["agent-host"], available: true, malformed: false,
    encounters, summary: `${name} summary.`, relevance: `${name} relevance.`, body: `# ${name}\n\n## Summary\n\n${name} summary.`, path: `.lmbrain-lite/memory/projects/${id}.md`,
    ...extra,
  };
}

const MEMORIES = [
  memory("MEM-001", "Atlas", { encounters: [encounter(1), encounter(8, "autonomous")] }),
  memory("MEM-002", "Billing", { relationship: "dependency", tags: ["queue"], available: false }),
  memory("MEM-003", "Legacy", { status: "archived", relationship: "upstream", tags: [], encounters: [encounter(200)] }),
];

describe("Project Memory (#42)", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocked.openMemoryEvidence.mockResolvedValue(undefined);
  });

  it("shows read-only cards with relationship, host, local copy and an encounter strip", () => {
    renderWithWorkspace(<MemoryView />, { state: { memories: MEMORIES } });
    expect(screen.getByLabelText("Project Memory actions")).toBeInTheDocument();
    expect(screen.getByText(/Ask the lead to remember or update/i)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^(create|archive|delete|edit)\b/i })).toBeNull();
    const atlas = screen.getByRole("button", { name: "Open MEM-001: Atlas" });
    expect(within(atlas).getByText("integration")).toBeDefined();
    expect(within(atlas).getByText("github.com")).toBeDefined();
    expect(within(atlas).getByRole("img", { name: "2 encounters, last seen yesterday" })).toBeDefined();
    expect(atlas.querySelectorAll(".lt-mem-strip-dot")).toHaveLength(2);
    expect(within(screen.getByRole("button", { name: "Open MEM-002: Billing" })).getByText("no local copy")).toBeDefined();
  });

  it("fades the records that were not seen for a long time", () => {
    renderWithWorkspace(<MemoryView />, { state: { memories: MEMORIES } });
    expect(screen.getByRole("button", { name: "Open MEM-001: Atlas" }).style.opacity).toBe("1");
    expect(Number(screen.getByRole("button", { name: "Open MEM-003: Legacy" }).style.opacity)).toBeLessThan(0.6);
  });

  it("filters with chips and the search", () => {
    renderWithWorkspace(<MemoryView />, { state: { memories: MEMORIES } });
    const cards = () => screen.queryAllByRole("button", { name: /^Open MEM-/ }).map((card) => card.getAttribute("aria-label"));
    fireEvent.click(within(screen.getByRole("group", { name: "Status" })).getByRole("button", { name: /archived/ }));
    expect(cards()).toEqual(["Open MEM-003: Legacy"]);
    fireEvent.click(within(screen.getByRole("group", { name: "Status" })).getByRole("button", { name: /^All/ }));
    fireEvent.click(within(screen.getByRole("group", { name: "Relationship" })).getByRole("button", { name: /dependency/ }));
    expect(cards()).toEqual(["Open MEM-002: Billing"]);
    fireEvent.click(within(screen.getByRole("group", { name: "Relationship" })).getByRole("button", { name: /^All/ }));
    fireEvent.click(within(screen.getByRole("group", { name: "Tags" })).getByRole("button", { name: /agent-host/ }));
    expect(cards()).toEqual(["Open MEM-001: Atlas"]);
    fireEvent.change(screen.getByLabelText("Search Project Memory"), { target: { value: "missing" } });
    expect(screen.getByText("No project memories match these filters")).toBeInTheDocument();
  });

  it("opens a drawer with the summary, the encounters and their evidence, and the provenance", async () => {
    renderWithWorkspace(<MemoryView />, { state: { memories: MEMORIES } });
    fireEvent.click(screen.getByRole("button", { name: "Open MEM-001: Atlas" }));
    const drawer = screen.getByRole("complementary", { name: "MEM-001 Atlas" });
    expect(within(drawer).getByText("Atlas relevance.")).toBeDefined();
    fireEvent.click(within(drawer).getByRole("tab", { name: "Encounters 2" }));
    expect(within(drawer).getByText("Seen 1 days ago.")).toBeDefined();
    expect(within(drawer).getByText("autonomous")).toBeDefined();
    fireEvent.click(within(drawer).getAllByRole("button", { name: "Open README.md in the local copy" })[0]!);
    await waitFor(() => expect(mocked.openMemoryEvidence).toHaveBeenCalledWith("MEM-001", "README.md"));
    fireEvent.click(within(drawer).getByRole("tab", { name: "Provenance" }));
    expect(within(drawer).getByText("E:/Git/Atlas")).toBeDefined();
    fireEvent.keyDown(drawer, { key: "Escape" });
    expect(screen.queryByRole("complementary", { name: "MEM-001 Atlas" })).toBeNull();
  });

  it("does not offer to open evidence without a local copy", () => {
    renderWithWorkspace(<MemoryView />, { state: { memories: MEMORIES } });
    fireEvent.click(screen.getByRole("button", { name: "Open MEM-002: Billing" }));
    const drawer = screen.getByRole("complementary", { name: "MEM-002 Billing" });
    fireEvent.click(within(drawer).getByRole("tab", { name: /Encounters/ }));
    expect(within(drawer).queryByRole("button", { name: /in the local copy/ })).toBeNull();
    expect(within(drawer).getByText("README.md")).toHaveAttribute("title", "The local copy is not available on this machine");
  });

  it("explains project memory when there is none", () => {
    renderWithWorkspace(<MemoryView />, { state: { memories: [] } });
    expect(screen.getByText("No project memory yet")).toBeDefined();
    expect(screen.getByText(/other repositories/)).toBeDefined();
  });
});

describe("Project Memory model", () => {
  const now = new Date("2026-09-30T12:00:00Z");

  it("says when a record was last seen and fades it after a month", () => {
    expect(seenAgo("2026-09-30T08:00:00Z", now)).toBe("today");
    expect(seenAgo("2026-09-27T08:00:00Z", now)).toBe("3 days ago");
    expect(seenAgo("2026-08-20T08:00:00Z", now)).toBe("6 weeks ago");
    expect(seenAgo("", now)).toBe("unknown");
    expect(staleness("2026-09-10T00:00:00Z", now)).toBe(1);
    expect(staleness("2026-01-01T00:00:00Z", now)).toBe(0.5);
  });

  it("places the encounters on a line from the first one to now", () => {
    const dots = encounterStrip([{ ...encounter(0), timestamp: "2026-09-20T12:00:00Z" }, { ...encounter(0), timestamp: "2026-09-10T12:00:00Z" }], now);
    expect(dots.map((dot) => Number(dot.x.toFixed(2)))).toEqual([0, 0.5]);
  });

  it("reads the remote host and matches the filters", () => {
    expect(remoteHost("git@gitlab.com:atlas/infra.git")).toBe("gitlab.com");
    expect(remoteHost("https://github.com/a/b")).toBe("github.com");
    expect(remoteHost("github.com/a/b")).toBe("github.com");
    expect(remoteHost(null)).toBeNull();
    const record = memory("MEM-009", "Zeta", { tags: ["x"] });
    expect(matchesFilter(record, { status: "all", relationship: "all", tags: ["x", "y"], query: "zeta" })).toBe(true);
    expect(matchesFilter(record, { status: "archived", relationship: "all", tags: [], query: "" })).toBe(false);
  });
});
