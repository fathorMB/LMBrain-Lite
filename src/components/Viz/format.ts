const integer = new Intl.NumberFormat("en-US", { maximumFractionDigits: 0 });
const compact = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 });

/** `12,345`: the default format of a counter. */
export function formatInteger(value: number): string {
  return integer.format(Math.round(value));
}

/** `12.3K`: for a value on a small surface. */
export function formatCompact(value: number): string {
  return compact.format(value);
}

/** `42%` from a ratio between 0 and 1. */
export function formatPercent(ratio: number): string {
  return `${Math.round(ratio * 100)}%`;
}
