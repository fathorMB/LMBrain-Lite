import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { MemoryView } from "../components/Memory/MemoryView";
import { renderWithWorkspace } from "../test/testUtils";

const memory = {
  id: "MEM-001", schema_version: 1, name: "Diorama", status: "active" as const,
  relationship: "integration" as const, repository_path: "E:/Git/Diorama", remote_url: "github.com/example/diorama",
  created: "2026-09-18T10:00:00+02:00", updated: "2026-09-18T12:00:00+02:00", last_seen: "2026-09-18T12:00:00+02:00",
  encounter_count: 1, tags: ["agent-host"], available: true, malformed: false,
  encounters: [{ timestamp: "2026-09-18T12:00:00+02:00", trigger: "explicit" as const, actor: "lead", context: "M-01/T-01", commit: "abc", branch: "main", dirty: false, observation: "Reads the MCP file.", evidence: [{ path: "README.md", note: "documents discovery" }] }],
  summary: "Local coding-agent host.", relevance: "LMBrain Lite configures it.", body: "# Diorama\n\n## Summary\n\nLocal coding-agent host.", path: ".lmbrain-lite/memory/projects/MEM-001-diorama.md",
};

describe("MemoryView", () => {
  it("renders read-only memory, filters it, and opens an accessible provenance dialog", () => {
    renderWithWorkspace(<MemoryView />, { state: { memories: [memory] } });
    expect(screen.getByLabelText("Project Memory actions")).toBeInTheDocument();
    expect(screen.getByText(/Ask the lead to remember or update/i)).toBeInTheDocument();
    expect(screen.getByText("Diorama")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /create|archive|delete|edit/i })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /Open MEM-001/i }));
    expect(screen.getByRole("dialog", { name: /Diorama/i })).toBeInTheDocument();
    expect(screen.getByText("Repository and encounter provenance")).toBeInTheDocument();
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.change(screen.getByLabelText("Search Project Memory"), { target: { value: "missing" } });
    expect(screen.getByText(/No project memories match these filters/i)).toBeInTheDocument();
    fireEvent.change(screen.getByLabelText("Search Project Memory"), { target: { value: "" } });
    fireEvent.change(screen.getByLabelText("Memory relationship"), { target: { value: "dependency" } });
    expect(screen.getByText(/No project memories match these filters/i)).toBeInTheDocument();
  });
});
