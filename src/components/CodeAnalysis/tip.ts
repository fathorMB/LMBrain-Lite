import type { FocusEvent, KeyboardEvent, PointerEvent, ReactNode } from "react";
import { hideTooltip, showTooltip, showTooltipFor } from "../Viz";

/**
 * The tooltip handlers for a chart mark: the tooltip follows the pointer,
 * opens on keyboard focus and closes on Escape.
 */
export function tipHandlers(content: () => ReactNode) {
  return {
    onPointerMove: (event: PointerEvent<Element>) => showTooltip(content(), event.clientX, event.clientY),
    onPointerLeave: () => hideTooltip(),
    onFocus: (event: FocusEvent<Element>) => showTooltipFor(content(), event.currentTarget),
    onBlur: () => hideTooltip(),
  };
}

/** Enter and Space do the action of a mark that is not a native button. Escape closes the tooltip. */
export function activateOnKey(action: () => void) {
  return (event: KeyboardEvent<Element>) => {
    if (event.key === "Escape") hideTooltip();
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      action();
    }
  };
}
