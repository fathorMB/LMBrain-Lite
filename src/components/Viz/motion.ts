import { useMemo, useSyncExternalStore } from "react";
import { gpuReduced, listenGpu } from "./gpu";

/** The key of the "Background motion" setting. The value is `"on"` or `"off"`. */
export const MOTION_STORAGE_KEY = "lmbrain-lite.motion";
/** The window event that Settings sends after it changes the setting. */
export const MOTION_EVENT = "lmbrain-lite-motion";

const REDUCED_QUERY = "(prefers-reduced-motion: reduce)";

function reducedMotionQuery(): MediaQueryList | null {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return null;
  return window.matchMedia(REDUCED_QUERY);
}

function settingIsOn(): boolean {
  try {
    return window.localStorage.getItem(MOTION_STORAGE_KEY) !== "off";
  } catch {
    return true;
  }
}

/** True when the operator setting is on, the GPU use is not reduced and the system does not ask for reduced motion. */
export function motionEnabled(): boolean {
  if (typeof window === "undefined") return false;
  return settingIsOn() && !gpuReduced() && !reducedMotionQuery()?.matches;
}

/**
 * Writes the state on `<html data-motion>`. The stylesheet sets the duration
 * variables (`--dur*`) to 0 when the value is `off`.
 */
export function applyMotionAttribute(): void {
  if (typeof document === "undefined") return;
  document.documentElement.dataset.motion = motionEnabled() ? "on" : "off";
}

function listen(handler: () => void): () => void {
  const query = reducedMotionQuery();
  window.addEventListener(MOTION_EVENT, handler);
  // Also hears the change of the storage from another window.
  const stopGpu = listenGpu(handler);
  query?.addEventListener?.("change", handler);
  return () => {
    window.removeEventListener(MOTION_EVENT, handler);
    stopGpu();
    query?.removeEventListener?.("change", handler);
  };
}

/** Call once at start-up: keeps `<html data-motion>` equal to the motion state. */
export function installMotion(): () => void {
  applyMotionAttribute();
  return listen(applyMotionAttribute);
}

function subscribe(onChange: () => void): () => void {
  return listen(() => {
    applyMotionAttribute();
    onChange();
  });
}

export interface Motion {
  /** False when the setting is off, the GPU use is reduced or the system asks for reduced motion. */
  enabled: boolean;
  /** The duration for a script animation: `ms` with motion on, 0 with motion off. */
  duration: (ms: number) => number;
}

/**
 * The only source of the motion state for components. CSS animations use the
 * duration variables; script animations (counters, d3 transitions) use this hook.
 */
export function useMotion(): Motion {
  const enabled = useSyncExternalStore(subscribe, motionEnabled, () => false);
  return useMemo(() => ({ enabled, duration: (ms: number) => (enabled ? ms : 0) }), [enabled]);
}
