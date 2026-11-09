import { type CSSProperties, type ReactNode } from "react";
import { AnimatedNumber, DeltaChip, type DeltaGood } from "./AnimatedNumber";
import { Sparkline } from "./Sparkline";

export interface KpiTileProps {
  label: string;
  value: number;
  format?: (value: number) => string;
  /** The difference from the reference, shown as `▲ +n` / `▼ −n`. */
  delta?: number;
  deltaLabel?: string;
  deltaGood?: DeltaGood;
  /** `true` shows the "now" badge; a string replaces its text. */
  now?: boolean | string;
  /** The trend of the value, drawn as a sparkline. */
  spark?: number[];
  /** A CSS colour for the sparkline and the glow. Default: the accent. */
  color?: string;
  /** A short line below the value when there is no delta. */
  hint?: ReactNode;
  className?: string;
}

/** A headline figure: label, animated value, delta, "now" badge, sparkline and a radial glow. */
export function KpiTile({
  label,
  value,
  format,
  delta,
  deltaLabel,
  deltaGood,
  now = false,
  spark,
  color = "var(--cyan)",
  hint,
  className,
}: KpiTileProps) {
  const style = { "--kpi-glow": `color-mix(in srgb, ${color} 22%, transparent)` } as CSSProperties;
  return (
    <div className={["lt-kpi", className].filter(Boolean).join(" ")} style={style}>
      <div className="lt-kpi-label">{label}</div>
      {now && <span className="lt-kpi-now">{now === true ? "now" : now}</span>}
      <div className="lt-kpi-value">
        <AnimatedNumber value={value} initial={0} format={format} />
      </div>
      {delta !== undefined ? (
        <div className="lt-kpi-delta">
          <DeltaChip value={delta} label={deltaLabel} good={deltaGood} format={format} />
        </div>
      ) : hint !== undefined ? (
        <div className="lt-kpi-hint">{hint}</div>
      ) : null}
      {spark && spark.length > 1 && <Sparkline className="lt-kpi-spark" data={spark} color={color} width={96} height={28} />}
    </div>
  );
}
