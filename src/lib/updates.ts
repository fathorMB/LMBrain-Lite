import { useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import { checkForUpdate, installUpdate, setUpdateCheckOnLaunch } from "./commands";
import type { UpdateBlocker, UpdateProgress, UpdateStatus } from "../types";

/**
 * The title bar and the Settings panel show the same update, so the state lives
 * outside both rather than being fetched twice and drifting.
 */
export interface UpdateState {
  status: UpdateStatus | null;
  checking: boolean;
  installing: boolean;
  progress: UpdateProgress | null;
  error: string | null;
}

const initial: UpdateState = {
  status: null,
  checking: false,
  installing: false,
  progress: null,
  error: null,
};

let state: UpdateState = initial;
const listeners = new Set<() => void>();

function set(next: Partial<UpdateState>) {
  state = { ...state, ...next };
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useUpdates(): UpdateState {
  return useSyncExternalStore(subscribe, () => state);
}

/** Test seam: reset the module state between cases. */
export function resetUpdateState() {
  state = initial;
  for (const listener of listeners) listener();
}

export async function check(): Promise<void> {
  if (state.checking || state.installing) return;
  set({ checking: true, error: null });
  try {
    set({ status: await checkForUpdate() });
  } catch (reason) {
    set({ error: reason instanceof Error ? reason.message : String(reason) });
  } finally {
    set({ checking: false });
  }
}

export async function install(): Promise<void> {
  if (state.installing || !state.status?.available_version) return;
  set({ installing: true, error: null, progress: { downloaded: 0, total: null } });
  let stop: (() => void) | undefined;
  try {
    stop = await listen<UpdateProgress>("update://progress", (event) => set({ progress: event.payload }));
  } catch {
    // Not running under Tauri, or events unavailable: install without progress.
  }
  try {
    await installUpdate();
    // The app restarts into the new version; nothing after this runs on success.
  } catch (reason) {
    set({ error: reason instanceof Error ? reason.message : String(reason) });
  } finally {
    stop?.();
    set({ installing: false, progress: null });
  }
}

export async function setCheckOnLaunch(enabled: boolean): Promise<void> {
  const settings = await setUpdateCheckOnLaunch(enabled);
  if (state.status) set({ status: { ...state.status, check_on_launch: settings.check_on_launch } });
}

/**
 * Every reason an operator can be shown, as something they can act on. A raw
 * "update check failed" leaves them with nowhere to go.
 */
export function blockerMessage(blocker: UpdateBlocker): string {
  switch (blocker) {
    case "no-token":
      return "No GitHub token is configured. Add one under Settings → General to check for updates.";
    case "token-rejected":
      return "GitHub rejected the stored token. Replace it under Settings → General.";
    case "no-access":
      return "The stored token cannot see the release repository. It needs access to fathorMB/LMBrain-Lite.";
    case "offline":
      return "GitHub could not be reached. Check the connection and try again.";
    case "no-release":
      return "The repository has no published release yet.";
    case "no-manifest":
      return "The newest release carries no update manifest, so it cannot be installed from here.";
    case "unsupported-platform":
      return "No installer in the release matches this operating system and architecture.";
    case "unexpected":
      return "GitHub answered with something unexpected. Try again shortly.";
  }
}

export function progressPercent(progress: UpdateProgress | null): number | null {
  if (!progress || !progress.total || progress.total <= 0) return null;
  return Math.min(100, Math.round((progress.downloaded / progress.total) * 100));
}
