import { useEffect, useState } from "react";
import { interpolateNumber } from "d3-interpolate";
import { formatInteger } from "./format";
import { useMotion } from "./motion";

export type DeltaGood = "up" | "down" | "none";

export interface DeltaChipProps {
  /** The difference from the reference. 0 shows a flat chip. */
  value: number;
  /** What the difference is measured against, for example `vs M-03`. */
  label?: string;
  /** Which direction is good. `none` gives a neutral colour. */
  good?: DeltaGood;
  format?: (value: number) => string;
}

/** `▲ +n` / `▼ −n` against a reference. The arrow and the sign carry the meaning, not only the colour. */
export function DeltaChip({ value, label, good = "up", format = formatInteger }: DeltaChipProps) {
  const direction = value > 0 ? "up" : value < 0 ? "down" : "flat";
  const tone = direction === "flat" || good === "none" ? "flat" : direction === good ? "good" : "bad";
  const arrow = direction === "up" ? "▲" : direction === "down" ? "▼" : "＝";
  const sign = direction === "up" ? "+" : direction === "down" ? "−" : "";
  return (
    <span className={`lt-delta lt-delta--${tone}`}>
      <span aria-hidden="true">{arrow} </span>
      {sign}
      {format(Math.abs(value))}
      {label ? <span className="lt-delta-label"> {label}</span> : null}
    </span>
  );
}

export interface AnimatedNumberProps {
  value: number;
  /** The value that the first count starts from. Default: `value` (no count on mount). */
  initial?: number;
  format?: (value: number) => string;
  /** The length of the count in milliseconds, with motion on. */
  duration?: number;
  delta?: number;
  deltaLabel?: string;
  deltaGood?: DeltaGood;
  className?: string;
}

interface Count {
  from: number;
  target: number;
  current: number;
}

const easeOutCubic = (t: number) => 1 - (1 - t) ** 3;

/**
 * A number that counts from the previous value to the new one. With motion
 * off it shows the new value immediately. Assistive technology always reads
 * the final value.
 */
export function AnimatedNumber({
  value,
  initial,
  format = formatInteger,
  duration = 700,
  delta,
  deltaLabel,
  deltaGood,
  className,
}: AnimatedNumberProps) {
  const motion = useMotion();
  const [count, setCount] = useState<Count>(() => {
    const start = initial ?? value;
    return { from: start, target: value, current: start };
  });

  const length = motion.duration(duration);

  // A new value starts a count from the number on screen. With motion off
  // there is no count: the number on screen is the new value.
  if (count.target !== value) {
    const start = length > 0 ? count.current : value;
    setCount({ from: start, target: value, current: start });
  }

  const { from, target } = count;
  useEffect(() => {
    if (from === target || length <= 0 || typeof requestAnimationFrame !== "function") return;
    const at = interpolateNumber(from, target);
    let start: number | null = null;
    let frame = requestAnimationFrame(function step(now: number) {
      if (start === null) start = now;
      const t = Math.min(1, (now - start) / length);
      setCount((previous) =>
        previous.target === target ? { ...previous, current: t >= 1 ? target : at(easeOutCubic(t)) } : previous,
      );
      if (t < 1) frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  }, [from, target, length]);

  const shown = length > 0 && count.target === value ? count.current : value;
  return (
    <span className={["lt-num", className].filter(Boolean).join(" ")}>
      <span aria-hidden="true" data-testid="animated-number">
        {format(shown)}
      </span>
      <span className="lt-viz-sr">{format(value)}</span>
      {delta !== undefined && (
        <>
          {" "}
          <DeltaChip value={delta} label={deltaLabel} good={deltaGood} format={format} />
        </>
      )}
    </span>
  );
}
