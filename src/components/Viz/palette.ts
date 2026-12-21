/**
 * The data palette of the app. Each value is also a CSS variable in
 * `src/styles/global.css`; a test fails when the two are different.
 *
 * Use the CSS variable for a style (`seriesColor`, `statusColor`, `actorColor`).
 * Use the hex value when a script computes with the colour (a d3 interpolator, a canvas).
 */

/** The series colours, in a fixed order. Give a colour to an entity, not to its rank. */
export const SERIES_HEX = [
  "#12a5bd",
  "#d95926",
  "#9085e9",
  "#84a021",
  "#d55181",
  "#3987e5",
  "#c98500",
  "#199e70",
  "#c264d6",
  "#e66767",
] as const;

export const STATUS_HEX = {
  done: "#34d399",
  active: "#22d3ee",
  review: "#c084fc",
  waiting: "#fbbf24",
  approved: "#5b8def",
  proposed: "#a78bfa",
  blocked: "#f87171",
  dropped: "#5c6b78",
} as const;

export const ACTOR_HEX = {
  lead: "#22d3ee",
  sub: "#a78bfa",
  operator: "#fbbf24",
} as const;

export type StatusName = keyof typeof STATUS_HEX;
export type ActorName = keyof typeof ACTOR_HEX;

const NEUTRAL = "var(--dim)";
const NEUTRAL_HEX = "#5c6b78";

function seriesIndex(index: number): number {
  const count = SERIES_HEX.length;
  return ((Math.trunc(index) % count) + count) % count;
}

/** The CSS variable of series `index` (0-based). After the last colour, the list starts again. */
export function seriesColor(index: number): string {
  return `var(--series-${seriesIndex(index) + 1})`;
}

export function seriesHex(index: number): string {
  return SERIES_HEX[seriesIndex(index)] ?? "";
}

function isStatus(status: string): status is StatusName {
  return Object.hasOwn(STATUS_HEX, status);
}

/** The colour of a milestone or task status. An unknown status gets the neutral colour. */
export function statusColor(status: string): string {
  return isStatus(status) ? `var(--status-${status})` : NEUTRAL;
}

export function statusHex(status: string): string {
  return isStatus(status) ? STATUS_HEX[status] : NEUTRAL_HEX;
}

/** The role of an actor without its machine part (#91): `lead@studio` gives `lead`. */
export function actorRole(actor: string): string {
  const trimmed = actor.trim();
  const at = trimmed.lastIndexOf("@");
  if (at > 0 && /^[a-z0-9-]+$/.test(trimmed.slice(at + 1))) return trimmed.slice(0, at);
  return trimmed;
}

/** The machine part of an actor (#91), or `null` when it has none. */
export function actorMachine(actor: string): string | null {
  const role = actorRole(actor);
  return role.length < actor.trim().length ? actor.trim().slice(role.length + 1) : null;
}

/** `sub:<name>` and `sub` are the sub-agent actor; other unknown actors are `null`. */
export function actorKind(actor: string): ActorName | null {
  const role = actorRole(actor);
  if (role === "sub" || role.startsWith("sub:")) return "sub";
  if (role === "lead" || role === "operator") return role;
  return null;
}

export function actorColor(actor: string): string {
  const kind = actorKind(actor);
  return kind ? `var(--actor-${kind})` : NEUTRAL;
}

export function actorHex(actor: string): string {
  const kind = actorKind(actor);
  return kind ? ACTOR_HEX[kind] : NEUTRAL_HEX;
}
