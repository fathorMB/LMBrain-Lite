import { describeMcpChip } from "../../lib/mcpStatus";
import type { McpStatus } from "../../types";

const DOT_CLASS = { good: "lt-dot", idle: "lt-dot lt-dot--idle", warn: "lt-dot lt-dot--warn" } as const;

/**
 * The MCP chip of the top bar (#32): `connected`, `idle`, `degraded` or
 * `missing`. The tooltip lists each connection and each registration
 * problem; a click opens the MCP view.
 */
export function McpChip({ status, onOpen, now }: { status: McpStatus | null; onOpen: () => void; now: number }) {
  const view = describeMcpChip(status, now);
  return (
    <button type="button" className="lt-chip lt-chip--btn" title={view.lines.join("\n")} aria-label={`${view.label}. Open the MCP view`} onClick={onOpen}>
      <span className={DOT_CLASS[view.tone]} data-tone={view.tone} />
      {view.label}
    </button>
  );
}
