import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { act, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { AnimatedNumber, MOTION_EVENT, MOTION_STORAGE_KEY, installMotion, motionEnabled, useMotion } from "../components/Viz";
import { ACTOR_HEX, SERIES_HEX, STATUS_HEX, actorColor, seriesColor, statusColor } from "../components/Viz/palette";

// Vitest does not load the content of a stylesheet import: read the file.
const css = readFileSync(resolve(process.cwd(), "src/styles/global.css"), "utf8").replaceAll("\r", "");

const sources = import.meta.glob<string>("../components/Viz/*.{ts,tsx}", { query: "?raw", import: "default", eager: true });

/** Replaces requestAnimationFrame with a queue that the test runs by hand. */
function stubFrames() {
  let queue: FrameRequestCallback[] = [];
  const request = vi.fn((callback: FrameRequestCallback) => {
    queue.push(callback);
    return queue.length;
  });
  vi.stubGlobal("requestAnimationFrame", request);
  vi.stubGlobal("cancelAnimationFrame", vi.fn());
  return {
    request,
    frame(now: number) {
      const due = queue;
      queue = [];
      act(() => due.forEach((callback) => callback(now)));
    },
  };
}

function stubReducedMotion(matches: boolean) {
  vi.stubGlobal(
    "matchMedia",
    vi.fn((query: string) => ({ matches: matches && query.includes("prefers-reduced-motion"), media: query, addEventListener() {}, removeEventListener() {} })),
  );
}

function setMotionSetting(value: "on" | "off") {
  window.localStorage.setItem(MOTION_STORAGE_KEY, value);
  window.dispatchEvent(new Event(MOTION_EVENT));
}

function Probe() {
  const motion = useMotion();
  return <span data-testid="probe">{`${motion.enabled ? "on" : "off"} ${motion.duration(700)}`}</span>;
}

const shown = () => screen.getByTestId("animated-number").textContent;

afterEach(() => {
  window.localStorage.clear();
  delete document.documentElement.dataset.motion;
  vi.unstubAllGlobals();
});

describe("motion state", () => {
  it("is on by default and off with the operator setting", () => {
    expect(motionEnabled()).toBe(true);
    window.localStorage.setItem(MOTION_STORAGE_KEY, "off");
    expect(motionEnabled()).toBe(false);
  });

  it("is off when the system asks for reduced motion", () => {
    stubReducedMotion(true);
    expect(motionEnabled()).toBe(false);
    render(<Probe />);
    expect(screen.getByTestId("probe")).toHaveTextContent("off 0");
  });

  it("writes the state on <html data-motion> and follows the setting", () => {
    const stop = installMotion();
    expect(document.documentElement.dataset.motion).toBe("on");
    setMotionSetting("off");
    expect(document.documentElement.dataset.motion).toBe("off");
    setMotionSetting("on");
    expect(document.documentElement.dataset.motion).toBe("on");
    stop();
    setMotionSetting("off");
    expect(document.documentElement.dataset.motion).toBe("on");
  });

  it("gives components the state and a duration of 0 with motion off", () => {
    render(<Probe />);
    expect(screen.getByTestId("probe")).toHaveTextContent("on 700");
    act(() => setMotionSetting("off"));
    expect(screen.getByTestId("probe")).toHaveTextContent("off 0");
    expect(document.documentElement.dataset.motion).toBe("off");
  });
});

describe("AnimatedNumber", () => {
  it("counts to the value with motion on", () => {
    const frames = stubFrames();
    render(<AnimatedNumber value={100} initial={0} duration={700} />);
    expect(shown()).toBe("0");
    frames.frame(1000);
    frames.frame(1350);
    const middle = Number(shown());
    expect(middle).toBeGreaterThan(0);
    expect(middle).toBeLessThan(100);
    frames.frame(1700);
    expect(shown()).toBe("100");
    // The count is complete: no more frames.
    const calls = frames.request.mock.calls.length;
    frames.frame(1800);
    expect(frames.request.mock.calls.length).toBe(calls);
  });

  it("counts from the number on screen when the value changes", () => {
    const frames = stubFrames();
    const { rerender } = render(<AnimatedNumber value={40} />);
    // Without `initial` there is no count on mount.
    expect(shown()).toBe("40");
    expect(frames.request).not.toHaveBeenCalled();
    rerender(<AnimatedNumber value={80} />);
    expect(shown()).toBe("40");
    frames.frame(0);
    frames.frame(700);
    expect(shown()).toBe("80");
  });

  it("shows the value immediately with motion off", () => {
    const frames = stubFrames();
    window.localStorage.setItem(MOTION_STORAGE_KEY, "off");
    const { rerender } = render(<AnimatedNumber value={100} initial={0} />);
    expect(shown()).toBe("100");
    rerender(<AnimatedNumber value={250} />);
    expect(shown()).toBe("250");
    expect(frames.request).not.toHaveBeenCalled();
  });

  it("shows the value immediately when the system asks for reduced motion", () => {
    const frames = stubFrames();
    stubReducedMotion(true);
    render(<AnimatedNumber value={64} initial={0} />);
    expect(shown()).toBe("64");
    expect(frames.request).not.toHaveBeenCalled();
  });

  it("stops the count when motion goes off", () => {
    const frames = stubFrames();
    render(<AnimatedNumber value={100} initial={0} />);
    frames.frame(0);
    act(() => setMotionSetting("off"));
    expect(shown()).toBe("100");
  });
});

describe("motion rules in the stylesheet", () => {
  const viz = css.slice(css.indexOf("/* ═══ Viz: shared visual components"));

  it("sets each duration variable to 0 with motion off", () => {
    const names = ["--dur-1", "--dur-2", "--dur-3", "--dur", "--dur-stagger"];
    const off = css.match(/:root\[data-motion="off"\] \{([^}]*)\}/)?.[1] ?? "";
    const reduced = css.match(/@media \(prefers-reduced-motion: reduce\) \{\s*:root \{([^}]*)\}/)?.[1] ?? "";
    for (const name of names) {
      expect(css).toMatch(new RegExp(`\\n  ${name}: \\d+ms;`));
      expect(off, `${name} with data-motion="off"`).toContain(`${name}: 0ms;`);
      expect(reduced, `${name} with prefers-reduced-motion`).toContain(`${name}: 0ms;`);
    }
  });

  it("animates the Viz styles only through the duration variables", () => {
    expect(viz.length).toBeGreaterThan(1000);
    const lines = viz.split("\n").filter((line) => /^\s*(animation|transition):/.test(line));
    expect(lines.length).toBeGreaterThan(8);
    for (const line of lines) {
      expect(line, line.trim()).toContain("var(--dur");
      expect(line.replace(/var\([^)]*\)/g, ""), line.trim()).not.toMatch(/\d(ms|s)\b/);
    }
  });

  it("keeps script animation behind useMotion()", () => {
    for (const [path, content] of Object.entries(sources)) {
      if (path.endsWith("/motion.ts")) continue;
      expect(content, `${path} must read the motion state from useMotion()`).not.toContain("prefers-reduced-motion");
      if (content.includes("requestAnimationFrame") || content.includes("d3-transition")) {
        expect(content, `${path} animates, thus it must use useMotion()`).toContain("useMotion(");
      }
    }
  });
});

describe("palette tokens", () => {
  const variable = (name: string) => css.match(new RegExp(`\\n  ${name}: (#[0-9a-f]{6});`))?.[1];

  it("has the same series colours in TypeScript and in global.css", () => {
    expect(SERIES_HEX).toHaveLength(10);
    SERIES_HEX.forEach((hex, index) => expect(variable(`--series-${index + 1}`), `--series-${index + 1}`).toBe(hex));
    expect(new Set(SERIES_HEX).size).toBe(SERIES_HEX.length);
  });

  it("has the same status and actor colours in TypeScript and in global.css", () => {
    for (const [name, hex] of Object.entries(STATUS_HEX)) expect(variable(`--status-${name}`), name).toBe(hex);
    for (const [name, hex] of Object.entries(ACTOR_HEX)) expect(variable(`--actor-${name}`), name).toBe(hex);
  });

  it("gives the CSS variable of a series, a status and an actor", () => {
    expect(seriesColor(0)).toBe("var(--series-1)");
    expect(seriesColor(10)).toBe("var(--series-1)");
    expect(statusColor("blocked")).toBe("var(--status-blocked)");
    expect(statusColor("unknown")).toBe("var(--dim)");
    expect(actorColor("lead")).toBe("var(--actor-lead)");
    expect(actorColor("sub:reviewer")).toBe("var(--actor-sub)");
    expect(actorColor("somebody")).toBe("var(--dim)");
  });
});
