import { useSyncExternalStore } from "react";

/**
 * The page copy of the "Reduce GPU use" setting. The value is `"low"` or
 * absent. The app data directory has the setting itself, because the app reads
 * it before the page is there; this copy lets the first paint obey it.
 */
export const GPU_STORAGE_KEY = "lmbrain-lite.gpu";
/** The window event that tells the page that the copy changed. */
export const GPU_EVENT = "lmbrain-lite-gpu";

/** True when the operator asks for the lowest GPU use. */
export function gpuReduced(): boolean {
  if (typeof window === "undefined") return false;
  try {
    return window.localStorage.getItem(GPU_STORAGE_KEY) === "low";
  } catch {
    return document.documentElement.dataset.gpu === "low";
  }
}

/** Writes the state on `<html data-gpu>`. The stylesheet removes the blur when the value is `low`. */
export function applyGpuAttribute(): void {
  if (typeof document === "undefined") return;
  document.documentElement.dataset.gpu = gpuReduced() ? "low" : "full";
}

/** Changes the page copy and tells the components. */
export function setGpuReduced(reduced: boolean): void {
  document.documentElement.dataset.gpu = reduced ? "low" : "full";
  try {
    if (reduced) window.localStorage.setItem(GPU_STORAGE_KEY, "low");
    else window.localStorage.removeItem(GPU_STORAGE_KEY);
  } catch {
    // The attribute then keeps the state for this window.
  }
  window.dispatchEvent(new Event(GPU_EVENT));
}

export function listenGpu(handler: () => void): () => void {
  window.addEventListener(GPU_EVENT, handler);
  window.addEventListener("storage", handler);
  return () => {
    window.removeEventListener(GPU_EVENT, handler);
    window.removeEventListener("storage", handler);
  };
}

/** Call once at start-up: keeps `<html data-gpu>` equal to the setting. */
export function installGpu(): () => void {
  applyGpuAttribute();
  return listenGpu(applyGpuAttribute);
}

export function useGpuReduced(): boolean {
  return useSyncExternalStore(listenGpu, gpuReduced, () => false);
}
