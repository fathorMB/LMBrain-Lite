import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import * as commands from "../lib/commands";
import type { McpStatus } from "../types";
import { useWorkspace } from "./useWorkspace";

/**
 * The state of the MCP sidecar for the open workspace (#32). It is read
 * again when a sidecar starts or stops (`mcp-presence-changed`), when the
 * brain changes (`file-changed`), and when the caller asks with `reload`.
 */
export function useMcpStatus(): { status: McpStatus | null; now: number; reload: () => Promise<void> } {
  const { state } = useWorkspace();
  const workspacePath = state.currentWorkspace?.path ?? null;
  const [status, setStatus] = useState<McpStatus | null>(null);
  // The clock for the ages in the UI (epoch seconds). It moves with each
  // answer and each 30 seconds; it does not read the sidecar state again.
  const [now, setNow] = useState(() => Date.now() / 1000);
  const requestRef = useRef(0);

  const reload = useCallback(async () => {
    const request = ++requestRef.current;
    let next: McpStatus | null = null;
    if (workspacePath) {
      try {
        next = (await commands.getMcpStatus()) ?? null;
      } catch {
        next = null;
      }
    }
    // A slow answer for an older request never replaces a newer one.
    if (request === requestRef.current) {
      setStatus(next);
      setNow(Date.now() / 1000);
    }
  }, [workspacePath]);

  useEffect(() => {
    void reload();
    const subscriptions = ["mcp-presence-changed", "file-changed"].map((event) =>
      listen(event, () => void reload()).catch(() => () => {}),
    );
    return () => {
      requestRef.current += 1;
      subscriptions.forEach((subscription) => void subscription.then((unlisten) => unlisten()));
    };
  }, [reload]);

  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now() / 1000), 30_000);
    return () => window.clearInterval(timer);
  }, []);

  return { status, now, reload };
}
