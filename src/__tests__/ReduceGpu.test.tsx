import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DotGrid } from "../components/Layout/DotGrid";
import { GPU_STORAGE_KEY, MOTION_STORAGE_KEY, installGpu, installMotion, motionEnabled, setGpuReduced } from "../components/Viz";

const css = readFileSync(resolve(process.cwd(), "src/styles/global.css"), "utf8").replaceAll("\r", "");

const context = { clearRect: vi.fn(), beginPath: vi.fn(), arc: vi.fn(), fill: vi.fn(), moveTo: vi.fn(), lineTo: vi.fn(), closePath: vi.fn(), stroke: vi.fn() };
const request = vi.fn(() => 1);

beforeEach(() => {
  vi.clearAllMocks();
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context as unknown as CanvasRenderingContext2D as never);
  vi.stubGlobal("requestAnimationFrame", request);
  vi.stubGlobal("cancelAnimationFrame", vi.fn());
});

afterEach(() => {
  window.localStorage.clear();
  delete document.documentElement.dataset.gpu;
  delete document.documentElement.dataset.motion;
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("Reduce GPU use (#89)", () => {
  it("writes the state on <html data-gpu>, stops the motion and keeps the motion setting", () => {
    window.localStorage.setItem(MOTION_STORAGE_KEY, "on");
    const stops = [installGpu(), installMotion()];
    expect(document.documentElement.dataset.gpu).toBe("full");
    expect(motionEnabled()).toBe(true);

    setGpuReduced(true);
    expect(document.documentElement.dataset.gpu).toBe("low");
    expect(document.documentElement.dataset.motion).toBe("off");
    expect(window.localStorage.getItem(MOTION_STORAGE_KEY)).toBe("on");

    setGpuReduced(false);
    expect(document.documentElement.dataset.gpu).toBe("full");
    expect(document.documentElement.dataset.motion).toBe("on");
    expect(window.localStorage.getItem(GPU_STORAGE_KEY)).toBeNull();
    stops.forEach((stop) => stop());
  });

  it("removes the canvas of the dot grid, and gives it back", () => {
    const { container } = render(<DotGrid />);
    expect(container.querySelector("canvas")).not.toBeNull();
    act(() => setGpuReduced(true));
    expect(container.querySelector("canvas")).toBeNull();
    act(() => setGpuReduced(false));
    expect(container.querySelector("canvas")).not.toBeNull();
  });

  it("draws the still dot grid again after a resize", () => {
    window.localStorage.setItem(MOTION_STORAGE_KEY, "off");
    render(<DotGrid />);
    expect(context.clearRect).toHaveBeenCalledTimes(1);
    fireEvent(window, new Event("resize"));
    expect(context.clearRect).toHaveBeenCalledTimes(2);
    expect(request).not.toHaveBeenCalled();
  });

  it("removes every blur in the stylesheet and makes the glass opaque", () => {
    const start = css.indexOf(':root[data-gpu="low"] {');
    expect(start).toBeGreaterThan(0);
    const rules = css.slice(start, css.indexOf("@media", start));
    expect(rules).toContain("backdrop-filter: none !important;");
    expect(rules).toContain("will-change: auto !important;");
    expect(rules).toMatch(/--glass: #[0-9a-f]{6};/);
    expect(rules).toMatch(/--glass-2: #[0-9a-f]{6};/);
  });
});
