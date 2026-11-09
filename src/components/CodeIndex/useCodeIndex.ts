import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useState } from "react";
import { getCodeIndexStatus } from "../../lib/commands";
import type { CodeIndexState, CodeIndexStatus } from "../../types";

export const CODE_INDEX_STATUS_EVENT = "code-index-status";

/** The Code Index status of the open workspace, kept current by the status event. */
export function useCodeIndexStatus() {
  const [status, setStatus] = useState<CodeIndexStatus | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      setStatus(await getCodeIndexStatus());
      setError(null);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    }
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => void refresh(), 0);
    const unlisten = listen<CodeIndexStatus>(CODE_INDEX_STATUS_EVENT, (event) => setStatus(event.payload)).catch(
      () => () => {},
    );
    return () => {
      window.clearTimeout(timer);
      void unlisten.then((stop) => stop());
    };
  }, [refresh]);

  return { status, error, refresh };
}

export interface StateView {
  label: string;
  pill: string;
}

export const STATE_VIEW: Record<CodeIndexState, StateView> = {
  disabled: { label: "off", pill: "neutral" },
  "binary-missing": { label: "setup needed", pill: "warn" },
  "binary-outdated": { label: "update needed", pill: "warn" },
  "not-indexed": { label: "not indexed", pill: "neutral" },
  indexing: { label: "indexing…", pill: "active" },
  syncing: { label: "syncing…", pill: "active" },
  ready: { label: "ready", pill: "done" },
  failed: { label: "failed", pill: "crit" },
};

/** True when the setup guide replaces the status. */
export function needsSetup(status: CodeIndexStatus | null): boolean {
  return status?.state === "binary-missing" || status?.state === "binary-outdated";
}

export type Platform = "windows" | "macos" | "linux";

export function currentPlatform(userAgent: string = typeof navigator === "undefined" ? "" : navigator.userAgent): Platform {
  const agent = userAgent.toLowerCase();
  if (agent.includes("windows")) return "windows";
  if (agent.includes("mac os") || agent.includes("macintosh")) return "macos";
  return "linux";
}

export interface InstallOption {
  platform: Platform | "any";
  label: string;
  commands: string[];
}

export const RELEASES_URL = "https://github.com/aovestdipaperino/tokensave/releases/latest";

const INSTALL_OPTIONS: InstallOption[] = [
  {
    platform: "windows",
    label: "Windows (Scoop)",
    commands: [
      "scoop bucket add tokensave https://github.com/aovestdipaperino/scoop-bucket",
      "scoop install tokensave",
    ],
  },
  { platform: "macos", label: "macOS (Homebrew)", commands: ["brew install aovestdipaperino/tap/tokensave"] },
  { platform: "any", label: "Any platform with Rust", commands: ["cargo install tokensave"] },
];

/** The install options, with the options for this platform first. */
export function installOptions(platform: Platform): InstallOption[] {
  const rank = (option: InstallOption) => (option.platform === platform ? 0 : option.platform === "any" ? 1 : 2);
  return [...INSTALL_OPTIONS].sort((a, b) => rank(a) - rank(b));
}
