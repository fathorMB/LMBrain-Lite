import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { CodeIndexCard, CodeIndexChip } from "../components/CodeIndex/CodeIndexCard";
import { installOptions, currentPlatform } from "../components/CodeIndex/useCodeIndex";
import {
  codeIndexCheckAgain,
  codeIndexRebuild,
  codeIndexSync,
  getCodeIndexSettings,
  getCodeIndexStatus,
  setCodeIndexEnabled,
  setTokensaveBin,
} from "../lib/commands";
import type { CodeIndexState, CodeIndexStatus } from "../types";

vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn().mockResolvedValue(() => {}) }));
vi.mock("../lib/commands", () => ({
  getCodeIndexStatus: vi.fn(),
  getCodeIndexSettings: vi.fn(),
  codeIndexCheckAgain: vi.fn(),
  codeIndexSync: vi.fn(),
  codeIndexRebuild: vi.fn(),
  setCodeIndexEnabled: vi.fn(),
  setTokensaveBin: vi.fn(),
}));

const writeText = vi.fn().mockResolvedValue(undefined);
Object.assign(navigator, { clipboard: { writeText } });

function status(state: CodeIndexState, overrides: Partial<CodeIndexStatus> = {}): CodeIndexStatus {
  const missing = state === "binary-missing";
  return {
    state,
    workspace: "D:/Projects/atlas",
    enabled_globally: true,
    enabled_for_workspace: state !== "disabled",
    binary: {
      found: !missing,
      executable: missing ? null : "C:/Users/dev/.cargo/bin/tokensave.exe",
      source: missing ? null : "well-known",
      version: missing ? null : state === "binary-outdated" ? "7.10.0" : "7.16.0",
      outdated: state === "binary-outdated",
      min_version: "7.16.0",
      detail: missing ? "tokensave is not on PATH or in the usual install locations (C:/x)" : null,
    },
    index: { present: state === "ready", default_branch: "main", tracked_branches: 1, db_bytes: 2_000_000, db_modified: null },
    entry: state === "ready" ? "owned" : "absent",
    last_sync: state === "ready" ? "2026-11-09T09:00:00+01:00" : null,
    last_error: state === "failed" ? "tokensave sync exited with Some(1)\nbad index" : null,
    job_started: null,
    ...overrides,
  };
}

beforeEach(() => {
  vi.mocked(getCodeIndexSettings).mockResolvedValue({ enabled: true, tokensave_bin: null, disabled_workspaces: [] });
  vi.mocked(codeIndexSync).mockResolvedValue(undefined);
  vi.mocked(codeIndexRebuild).mockResolvedValue(undefined);
  vi.mocked(setCodeIndexEnabled).mockResolvedValue({ enabled: true, tokensave_bin: null, disabled_workspaces: [] });
});

describe("CodeIndexCard", () => {
  it("shows a ready index with its binary and actions", async () => {
    vi.mocked(getCodeIndexStatus).mockResolvedValue(status("ready"));
    render(<CodeIndexCard platform="windows" />);
    expect(await screen.findByText("ready")).toBeInTheDocument();
    expect(screen.getByText("C:/Users/dev/.cargo/bin/tokensave.exe")).toBeInTheDocument();
    expect(screen.getByText("Executable (usual install location)")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Sync now" }));
    await waitFor(() => expect(codeIndexSync).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "Turn off for this workspace" }));
    await waitFor(() => expect(setCodeIndexEnabled).toHaveBeenCalledWith("workspace", false));
  });

  it("guides the setup when tokensave is missing, Windows commands first", async () => {
    vi.mocked(getCodeIndexStatus).mockResolvedValue(status("binary-missing"));
    vi.mocked(codeIndexCheckAgain).mockResolvedValue(status("ready").binary);
    render(<CodeIndexCard platform="windows" />);
    expect(await screen.findByText("setup needed")).toBeInTheDocument();
    const setup = screen.getByLabelText("tokensave setup");
    expect(setup.textContent).toContain("scoop install tokensave");
    expect(setup.textContent?.indexOf("Windows (Scoop)")).toBeLessThan(setup.textContent?.indexOf("macOS") ?? 0);
    expect(setup.textContent).toContain("Do not run tokensave install");
    expect(setup.textContent).toContain("tokensave disable-upload-counter");
    expect(screen.getByText(/C:\/x/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Sync now" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Copy: Windows (Scoop)" }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(expect.stringContaining("scoop bucket add tokensave")));
    fireEvent.click(screen.getByRole("button", { name: "Check again" }));
    await waitFor(() => expect(codeIndexCheckAgain).toHaveBeenCalled());
  });

  it("offers the upgrade when tokensave is outdated", async () => {
    vi.mocked(getCodeIndexStatus).mockResolvedValue(status("binary-outdated"));
    render(<CodeIndexCard platform="macos" />);
    expect(await screen.findByText("update needed")).toBeInTheDocument();
    expect(screen.getByLabelText("tokensave setup").textContent).toContain("tokensave upgrade");
  });

  it("shows what tokensave said when the index fails, and a foreign entry", async () => {
    vi.mocked(getCodeIndexStatus).mockResolvedValue(status("failed", { entry: "foreign" }));
    render(<CodeIndexCard platform="linux" />);
    expect(await screen.findByText("failed")).toBeInTheDocument();
    expect(screen.getByText(/bad index/)).toBeInTheDocument();
    expect(screen.getByText(/registered outside LMBrain Lite/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Rebuild index" }));
    await waitFor(() => expect(codeIndexRebuild).toHaveBeenCalled());
  });

  it("refuses a bad tokensave path with the reason", async () => {
    vi.mocked(getCodeIndexStatus).mockResolvedValue(status("binary-missing"));
    vi.mocked(setTokensaveBin).mockRejectedValue(new Error("The tokensave path must be absolute; `tokensave` is relative"));
    render(<CodeIndexCard platform="windows" />);
    const input = await screen.findByLabelText("tokensave path on this machine");
    await waitFor(() => expect(input).not.toBeDisabled());
    fireEvent.change(input, { target: { value: "tokensave" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("must be absolute");
  });
});

describe("CodeIndexChip", () => {
  it("links the Environment page and hides when the index is off", async () => {
    vi.mocked(getCodeIndexStatus).mockResolvedValue(status("indexing"));
    const open = vi.fn();
    const { unmount } = render(<CodeIndexChip onOpen={open} />);
    fireEvent.click(await screen.findByRole("button", { name: "Code index: indexing…" }));
    expect(open).toHaveBeenCalled();
    unmount();

    vi.mocked(getCodeIndexStatus).mockClear();
    vi.mocked(getCodeIndexStatus).mockResolvedValue(status("disabled"));
    render(<CodeIndexChip onOpen={open} />);
    await waitFor(() => expect(getCodeIndexStatus).toHaveBeenCalled());
    await Promise.resolve();
    expect(screen.queryByRole("button", { name: /Code index/ })).toBeNull();
  });
});

describe("install options", () => {
  it("puts the current platform first and keeps cargo for every platform", () => {
    expect(installOptions("macos")[0].label).toContain("macOS");
    expect(installOptions("linux")[0].label).toContain("Rust");
    expect(currentPlatform("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe("windows");
    expect(currentPlatform("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)")).toBe("macos");
  });
});
