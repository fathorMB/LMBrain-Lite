import type { DesignMockup } from "../../types";
import { designPreviewUrl, type DesignTheme } from "../../lib/designPreview";

export interface Device {
  id: DeviceId;
  label: string;
  icon: string;
  width: number;
  height: number;
}

export type DeviceId = "desktop" | "tablet" | "mobile";

/** The device frames of the viewer, in CSS pixels. */
export const DEVICES: Device[] = [
  { id: "desktop", label: "Desktop", icon: "device_desktop", width: 1440, height: 900 },
  { id: "tablet", label: "Tablet", icon: "device_tablet", width: 834, height: 1112 },
  { id: "mobile", label: "Mobile", icon: "device_mobile", width: 390, height: 844 },
];

export function deviceOf(id: string): Device {
  return DEVICES.find((device) => device.id === id) ?? DEVICES[0]!;
}

/** `fit` scales the frame into the stage; a number is a fixed scale. */
export type Zoom = "fit" | number;
export const ZOOMS: Zoom[] = ["fit", 0.5, 0.75, 1];

export function zoomLabel(zoom: Zoom): string {
  return zoom === "fit" ? "Fit" : `${Math.round(zoom * 100)}%`;
}

export function parseZoom(value: string): Zoom {
  if (value === "fit") return "fit";
  const number = Number(value);
  return Number.isFinite(number) && number > 0 ? number : "fit";
}

/**
 * The scale of a device frame. `fit` never enlarges the frame. An empty
 * stage (not measured yet) gives a small scale, not zero.
 */
export function frameScale(device: Pick<Device, "width" | "height">, stage: { width: number; height: number }, zoom: Zoom, gutter = 32): number {
  if (zoom !== "fit") return zoom;
  const width = stage.width - gutter;
  const height = stage.height - gutter;
  if (width <= 0 || height <= 0) return 0.25;
  return Math.max(0.1, Math.min(1, width / device.width, height / device.height));
}

/** The width that a gallery thumbnail renders at before it is scaled down. */
export const THUMB_WIDTH = 1280;
export const THUMB_HEIGHT = 800;

export function mockupTitle(mockup: DesignMockup): string {
  return mockup.manifest_title?.trim() || mockup.name;
}

export function mockupDescription(mockup: DesignMockup): string | null {
  return mockup.manifest_description?.trim() || mockup.summary?.trim() || null;
}

/** The file name of the entry, for example `index.html`. */
export function entryFile(mockup: DesignMockup): string {
  const relative = mockup.entry_path.startsWith(`${mockup.path}/`) ? mockup.entry_path.slice(mockup.path.length + 1) : mockup.entry_path.split("/").pop();
  return relative || mockup.entry_path;
}

export function formatBytes(size: number): string {
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${Math.round(size / 1024)} KB`;
  return `${(size / (1024 * 1024)).toFixed(1)} MB`;
}

/** `just now`, `12 min ago`, `2 h ago`, `yesterday`, `5 d ago`, or the date. */
export function changedLabel(mockup: DesignMockup, now: Date = new Date()): string | null {
  if (!mockup.modified_at) return null;
  const at = new Date(mockup.modified_at);
  if (Number.isNaN(at.getTime())) return null;
  const minutes = Math.floor((now.getTime() - at.getTime()) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  if (days === 1) return "yesterday";
  if (days < 30) return `${days} d ago`;
  return localStamp(mockup.modified_at).slice(0, 10);
}

/** `YYYY-MM-DD HH:MM` in local time, or the input when it does not parse. */
export function localStamp(iso: string): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return iso;
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())} ${pad(at.getHours())}:${pad(at.getMinutes())}`;
}

/** Newest first; mockups without a date go last, by name. */
export function sortMockups(mockups: DesignMockup[]): DesignMockup[] {
  return [...mockups].sort((left, right) => {
    const a = left.modified_at ? Date.parse(left.modified_at) : Number.NEGATIVE_INFINITY;
    const b = right.modified_at ? Date.parse(right.modified_at) : Number.NEGATIVE_INFINITY;
    if (a !== b) return b - a;
    return mockupTitle(left).localeCompare(mockupTitle(right));
  });
}

export function matchesQuery(mockup: DesignMockup, query: string): boolean {
  const needle = query.trim().toLowerCase();
  if (!needle) return true;
  return [mockupTitle(mockup), mockup.name, mockupDescription(mockup) ?? "", mockup.group ?? "", mockup.entry_path].some((text) => text.toLowerCase().includes(needle));
}

/** The groups of variants with their sizes, largest first. */
export function groupCounts(mockups: DesignMockup[]): Array<[string, number]> {
  const counts = new Map<string, number>();
  for (const mockup of mockups) {
    if (mockup.group) counts.set(mockup.group, (counts.get(mockup.group) ?? 0) + 1);
  }
  return [...counts.entries()].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
}

/**
 * The default pair for Compare from one mockup: the next variant of its
 * group, else the next mockup of the list. `null` when there is only one.
 */
export function comparePartner(mockups: DesignMockup[], id: string): string | null {
  const index = mockups.findIndex((mockup) => mockup.id === id);
  if (index < 0 || mockups.length < 2) return null;
  const self = mockups[index]!;
  if (self.group) {
    const siblings = mockups.filter((mockup) => mockup.group === self.group);
    if (siblings.length > 1) {
      const at = siblings.findIndex((mockup) => mockup.id === id);
      return siblings[(at + 1) % siblings.length]!.id;
    }
  }
  return mockups[(index + 1) % mockups.length]!.id;
}

/** The theme to show: the chosen one when the mockup supports it, else none (its own default). */
export function themeFor(mockup: DesignMockup, chosen: DesignTheme | null): DesignTheme | undefined {
  if (!chosen) return undefined;
  return mockup.themes.includes(chosen) ? chosen : undefined;
}

/** True when both themes can be chosen. A single declared theme is fixed. */
export function canToggleTheme(mockup: DesignMockup): boolean {
  return mockup.themes.includes("light") && mockup.themes.includes("dark");
}

/**
 * The sandbox of every preview frame. The mockups run their scripts, but on
 * the origin of the preview protocol, not on the origin of the app.
 */
export const PREVIEW_SANDBOX = "allow-scripts allow-forms allow-pointer-lock allow-same-origin";

/** The URL of a mockup preview with the forced theme, if any. */
export function previewSrc(mockup: DesignMockup, theme: DesignTheme | undefined): string {
  return designPreviewUrl(mockup.entry_path, navigator.userAgent, theme);
}
