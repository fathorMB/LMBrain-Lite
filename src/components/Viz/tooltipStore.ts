import {
  useId,
  useSyncExternalStore,
  type FocusEvent,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from "react";

/** The id of the one tooltip element. `aria-describedby` points to it. */
export const TOOLTIP_ID = "lt-tooltip";

export interface TooltipState {
  open: boolean;
  owner: string | null;
  content: ReactNode;
  x: number;
  y: number;
  /** `pointer`: `x`,`y` is the pointer. `element`: `x`,`y` is the bottom centre of the element. */
  anchor: "pointer" | "element";
}

const CLOSED: TooltipState = { open: false, owner: null, content: null, x: 0, y: 0, anchor: "pointer" };

let state: TooltipState = CLOSED;
const listeners = new Set<() => void>();

function set(next: TooltipState) {
  state = next;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

function snapshot(): TooltipState {
  return state;
}

/** Opens the tooltip at a pointer position. Use it from chart code that has many marks. */
export function showTooltip(content: ReactNode, x: number, y: number, owner: string | null = null): void {
  set({ open: true, owner, content, x, y, anchor: "pointer" });
}

/** Opens the tooltip below an element. Use it for keyboard focus. */
export function showTooltipFor(content: ReactNode, element: Element, owner: string | null = null): void {
  const box = element.getBoundingClientRect();
  set({ open: true, owner, content, x: box.left + box.width / 2, y: box.bottom, anchor: "element" });
}

/** Closes the tooltip. With `owner`, it closes only when that owner opened it. */
export function hideTooltip(owner?: string | null): void {
  if (!state.open) return;
  if (owner !== undefined && state.owner !== owner) return;
  set(CLOSED);
}

export function useTooltipState(): TooltipState {
  return useSyncExternalStore(subscribe, snapshot, snapshot);
}

export interface TooltipTargetProps {
  onPointerEnter?: (event: PointerEvent<Element>) => void;
  onPointerMove?: (event: PointerEvent<Element>) => void;
  onPointerLeave?: (event: PointerEvent<Element>) => void;
  onFocus?: (event: FocusEvent<Element>) => void;
  onBlur?: (event: FocusEvent<Element>) => void;
  onKeyDown?: (event: KeyboardEvent<Element>) => void;
  "aria-describedby"?: string;
}

/**
 * Gives an element the app tooltip: spread the result on the element. The
 * tooltip follows the pointer, opens on keyboard focus and closes on Escape.
 * An empty `content` gives no tooltip.
 */
export function useTooltip(content: ReactNode): TooltipTargetProps {
  const owner = useId();
  const current = useTooltipState();
  if (content === null || content === undefined || content === false || content === "") return {};
  return {
    onPointerEnter: (event) => showTooltip(content, event.clientX, event.clientY, owner),
    onPointerMove: (event) => showTooltip(content, event.clientX, event.clientY, owner),
    onPointerLeave: () => hideTooltip(owner),
    onFocus: (event) => showTooltipFor(content, event.currentTarget, owner),
    onBlur: () => hideTooltip(owner),
    onKeyDown: (event) => {
      if (event.key === "Escape") hideTooltip(owner);
    },
    "aria-describedby": current.open && current.owner === owner ? TOOLTIP_ID : undefined,
  };
}
