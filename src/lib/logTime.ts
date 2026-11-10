// The log timestamps (`LOG.md`, `updated:` fields) are local and
// minute-precision: `2026-09-04T11:52`, sometimes a bare date.

/** The local `Date` of a log timestamp, or `null` when it does not parse. */
export function parseLogTime(value: string): Date | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::(\d{2}))?)?/.exec(value.trim());
  if (!match) return null;
  const [, y, mo, d, h = "0", mi = "0", s = "0"] = match;
  const date = new Date(Number(y), Number(mo) - 1, Number(d), Number(h), Number(mi), Number(s));
  return Number.isNaN(date.getTime()) ? null : date;
}

/** `just now`, `12 min ago`, `2 h ago`, `yesterday`, `5 d ago`, or the date. */
export function relativeTime(value: string, now: Date = new Date()): string {
  const at = parseLogTime(value);
  if (!at) return value;
  const minutes = Math.floor((now.getTime() - at.getTime()) / 60_000);
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  const days = Math.floor(hours / 24);
  if (days === 1) return "yesterday";
  if (days < 30) return `${days} d ago`;
  return value.slice(0, 10);
}

/** `YYYY-MM-DD` of a local date. */
export function localDay(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
}
