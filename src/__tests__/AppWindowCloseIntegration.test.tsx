import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ReactNode } from "react";
import App from "../App";

type CloseEvent = { preventDefault: () => void };
type CloseHandler = (event: CloseEvent) => void | Promise<void>;

const mocks = vi.hoisted(() => ({
  closeHandler: undefined as CloseHandler | undefined,
  destroy: vi.fn().mockResolvedValue(undefined),
  stopWatcher: vi.fn<() => Promise<void>>(),
  unlisten: vi.fn(),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    destroy: mocks.destroy,
    onCloseRequested: vi.fn(async (handler: CloseHandler) => {
      mocks.closeHandler = handler;
      return mocks.unlisten;
    }),
  }),
}));

vi.mock("../lib/commands", () => ({
  stopWatcher: mocks.stopWatcher,
}));

vi.mock("../context/WorkspaceContext", () => ({
  WorkspaceProvider: ({ children }: { children: ReactNode }) => children,
}));

vi.mock("../hooks/useWorkspace", () => ({
  useWorkspace: () => ({
    toggleCmdk: vi.fn(),
    closeCmdk: vi.fn(),
  }),
}));

vi.mock("../components/Layout/AppShell", () => ({
  AppShell: () => null,
}));

describe("App window close integration", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.closeHandler = undefined;
  });

  afterEach(() => {
    cleanup();
  });

  it("prevents native destruction until the file watcher has stopped", async () => {
    let watcherStopped: () => void = () => {};
    mocks.stopWatcher.mockReturnValue(
      new Promise((resolve) => {
        watcherStopped = resolve;
      }),
    );
    render(<App />);
    await waitFor(() => expect(mocks.closeHandler).toBeDefined());

    const preventDefault = vi.fn();
    const request = mocks.closeHandler?.({ preventDefault });

    expect(preventDefault).toHaveBeenCalledTimes(1);
    expect(mocks.stopWatcher).toHaveBeenCalledTimes(1);
    expect(mocks.destroy).not.toHaveBeenCalled();

    watcherStopped();
    await request;

    expect(mocks.destroy).toHaveBeenCalledTimes(1);
  });

  it("closes directly, and ignores a second request while the first is in flight", async () => {
    mocks.stopWatcher.mockResolvedValue(undefined);
    render(<App />);
    await waitFor(() => expect(mocks.closeHandler).toBeDefined());

    const preventDefault = vi.fn();
    const first = mocks.closeHandler?.({ preventDefault });
    const second = mocks.closeHandler?.({ preventDefault });
    await Promise.all([first, second]);

    expect(preventDefault).toHaveBeenCalledTimes(2);
    expect(mocks.destroy).toHaveBeenCalledTimes(1);
  });
});
