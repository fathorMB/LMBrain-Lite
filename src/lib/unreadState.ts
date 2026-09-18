// ─── Shared unread/read-state model for sidebar badges ────────────
//
// One policy for every page that owns a collection of items:
//
//   * an item contributes a signature built from its state and its last
//     modification;
//   * an item is UNREAD when its id is unknown for that page, or when its
//     signature differs from the one recorded the last time the page was
//     displayed;
//   * opening a page marks everything currently displayed on it as read;
//   * read state is persisted per workspace.
//
// Roadmap counts milestones waiting for approval on top of the unread rule:
// a `proposed` milestone stays badged until the operator acts on it.

export const UNREAD_PAGES = ["roadmap", "dreams", "memory", "feedback", "skills"] as const;

export type UnreadPage = (typeof UNREAD_PAGES)[number];

export interface UnreadItem {
  id: string;
  signature: string;
}

export type PageItems = Record<UnreadPage, UnreadItem[]>;

export type ReadState = Partial<Record<UnreadPage, Record<string, string>>>;

interface ArtifactLike {
  id?: string | null;
  status?: string | null;
  updated?: string | null;
  path?: string | null;
  malformed?: boolean | null;
}

interface FeedbackNoteLike {
  id?: string | null;
  timestamp?: string | null;
  severity?: string | null;
}

export interface UnreadSource {
  milestones?: ArtifactLike[] | null;
  dreams?: ArtifactLike[] | null;
  memories?: ArtifactLike[] | null;
  skills?: ArtifactLike[] | null;
  kitFeedbackNotes?: FeedbackNoteLike[] | null;
}

const STORAGE_PREFIX = "lmbrain-lite.readState.v1:";

export function isUnreadPage(view: string): view is UnreadPage {
  return (UNREAD_PAGES as readonly string[]).includes(view);
}

function emptyPageItems(): PageItems {
  return { roadmap: [], dreams: [], memory: [], feedback: [], skills: [] };
}

export function toUnreadItems(namespace: string, items: ArtifactLike[] | null | undefined): UnreadItem[] {
  if (!Array.isArray(items)) return [];
  return items.map((item, index) => {
    const rawId = typeof item?.id === "string" ? item.id.trim() : "";
    const rawPath = typeof item?.path === "string" ? item.path.trim() : "";
    const identity = rawId || rawPath || `#${index}`;
    const status = typeof item?.status === "string" ? item.status : "";
    const updated = typeof item?.updated === "string" ? item.updated : "";
    const malformed = item?.malformed ? "malformed" : "";
    return { id: `${namespace}:${identity}`, signature: `${status}|${updated}|${malformed}` };
  });
}

function toFeedbackItems(notes: FeedbackNoteLike[] | null | undefined): UnreadItem[] {
  if (!Array.isArray(notes)) return [];
  return notes.map((note, index) => {
    const rawId = typeof note?.id === "string" ? note.id.trim() : "";
    const timestamp = typeof note?.timestamp === "string" ? note.timestamp : "";
    const severity = typeof note?.severity === "string" ? note.severity : "";
    return { id: `feedback:${rawId || `#${index}`}`, signature: `${severity}|${timestamp}` };
  });
}

export function collectPageItems(source: UnreadSource | null | undefined): PageItems {
  const items = emptyPageItems();
  if (!source) return items;
  items.roadmap = toUnreadItems("milestone", source.milestones);
  items.dreams = toUnreadItems("dream", source.dreams);
  items.memory = toUnreadItems("memory", source.memories);
  items.feedback = toFeedbackItems(source.kitFeedbackNotes);
  items.skills = toUnreadItems("skill", source.skills);
  return items;
}

export function countUnread(items: UnreadItem[], read: Record<string, string> | undefined): number {
  if (!Array.isArray(items) || items.length === 0) return 0;
  if (!read) return items.length;
  let count = 0;
  for (const item of items) {
    if (read[item.id] !== item.signature) count += 1;
  }
  return count;
}

export function countAllUnread(pageItems: PageItems, readState: ReadState): Record<UnreadPage, number> {
  const counts = {} as Record<UnreadPage, number>;
  for (const page of UNREAD_PAGES) {
    counts[page] = countUnread(pageItems[page] ?? [], readState[page]);
  }
  return counts;
}

function sameEntries(a: Record<string, string> | undefined, b: Record<string, string>): boolean {
  if (!a) return false;
  const aKeys = Object.keys(a);
  if (aKeys.length !== Object.keys(b).length) return false;
  return aKeys.every((key) => a[key] === b[key]);
}

export function markItemsRead(readState: ReadState, page: UnreadPage, items: UnreadItem[]): ReadState {
  const next: Record<string, string> = {};
  const previous = readState[page];
  for (const item of items ?? []) {
    next[item.id] = item.signature;
  }
  if (sameEntries(previous, next)) return readState;
  return { ...readState, [page]: next };
}

export function markItemRead(readState: ReadState, page: UnreadPage, item: UnreadItem | null): ReadState {
  if (!item) return readState;
  const previous = readState[page] ?? {};
  if (previous[item.id] === item.signature) return readState;
  return { ...readState, [page]: { ...previous, [item.id]: item.signature } };
}

export function seedAllRead(pageItems: PageItems): ReadState {
  const state: ReadState = {};
  for (const page of UNREAD_PAGES) {
    const entries: Record<string, string> = {};
    for (const item of pageItems[page] ?? []) {
      entries[item.id] = item.signature;
    }
    state[page] = entries;
  }
  return state;
}

export function readStateStorageKey(workspacePath: string): string {
  return `${STORAGE_PREFIX}${workspacePath}`;
}

function isValidReadState(value: unknown): value is ReadState {
  if (!value || typeof value !== "object" || Array.isArray(value)) return false;
  return Object.entries(value as Record<string, unknown>).every(([page, entries]) => {
    if (!isUnreadPage(page)) return true;
    if (!entries || typeof entries !== "object" || Array.isArray(entries)) return false;
    return Object.values(entries as Record<string, unknown>).every((signature) => typeof signature === "string");
  });
}

export function loadReadState(workspacePath: string): ReadState | null {
  try {
    const raw = globalThis.localStorage?.getItem(readStateStorageKey(workspacePath));
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (!isValidReadState(parsed)) return null;
    const state: ReadState = {};
    for (const page of UNREAD_PAGES) {
      const entries = (parsed as ReadState)[page];
      if (entries) state[page] = entries;
    }
    return state;
  } catch {
    return null;
  }
}

export function saveReadState(workspacePath: string, readState: ReadState): void {
  try {
    globalThis.localStorage?.setItem(readStateStorageKey(workspacePath), JSON.stringify(readState));
  } catch {
    // Read state is a convenience: never break navigation over storage limits.
  }
}

export function navItemAccessibleName(label: string, unread: number): string {
  if (unread <= 0) return label;
  return `${label}, ${unread} unread item${unread === 1 ? "" : "s"}`;
}
