import { useLayoutEffect, useRef, type RefObject } from "react";
import { useMotion } from "../Viz";

/**
 * Slides the children of `container` that have a `data-flip` key from their
 * old place to the new one after each render (the FLIP technique). With
 * motion off they jump. The offset is measured inside the container, so a
 * scroll of the page does not start an animation.
 */
export function useFlip(container: RefObject<HTMLElement | null>, duration = 280): void {
  const places = useRef(new Map<string, number>());
  const motion = useMotion();

  useLayoutEffect(() => {
    const root = container.current;
    if (!root) return;
    const next = new Map<string, number>();
    for (const element of Array.from(root.querySelectorAll<HTMLElement>("[data-flip]"))) {
      const key = element.dataset.flip!;
      const top = element.offsetTop;
      next.set(key, top);
      const before = places.current.get(key);
      const delta = before === undefined ? 0 : before - top;
      if (delta !== 0 && motion.enabled && typeof element.animate === "function") {
        element.animate([{ transform: `translateY(${delta}px)` }, { transform: "translateY(0)" }], {
          duration: motion.duration(duration),
          easing: "cubic-bezier(0.2, 0.7, 0.2, 1)",
        });
      }
    }
    places.current = next;
  });
}
