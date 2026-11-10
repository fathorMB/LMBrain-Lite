import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import * as commands from "../../lib/commands";
import { useWorkspace } from "../../hooks/useWorkspace";
import type { CodeSnapshotHead } from "../../types";
import { buildPoints, type CodePoint } from "./model";

export interface CodeAnalysisState {
  loading: boolean;
  error: string | null;
  points: CodePoint[];
}

async function loadPoints(): Promise<CodePoint[]> {
  const history = await commands.getCodeHistory();
  const ids = (history ?? []).map((head) => head.milestone).filter((id): id is string => typeof id === "string");
  const [current, currentNote, snapshots, notes] = await Promise.all([
    commands.getCodeSnapshot(),
    commands.getCodeNote().catch(() => null),
    Promise.all(ids.map((id) => commands.getCodeSnapshot(id).catch(() => null))),
    Promise.all(ids.map((id) => commands.getCodeNote(id).catch(() => null))),
  ]);
  const milestones = snapshots.flatMap((snapshot, index) =>
    snapshot ? [{ snapshot: { ...snapshot, milestone: snapshot.milestone ?? ids[index] ?? null }, note: notes[index] ?? null }] : [],
  );
  return buildPoints(milestones, current ?? null, currentNote ?? null);
}

/** Calls `reload` now, and again each time a file of the brain changes. */
function useBrainReload(reload: () => Promise<void>, cancel: () => void): void {
  useEffect(() => {
    void reload();
    const subscription = listen("file-changed", () => void reload()).catch(() => () => {});
    return () => {
      cancel();
      void subscription.then((unlisten) => unlisten());
    };
  }, [reload, cancel]);
}

/**
 * The code snapshots of the open workspace, with the notes of the lead. The
 * data is read again when the sidecar writes a snapshot or a note.
 */
export function useCodeAnalysis(): CodeAnalysisState {
  const { state } = useWorkspace();
  const workspacePath = state.currentWorkspace?.path ?? null;
  const [data, setData] = useState<CodeAnalysisState>({ loading: true, error: null, points: [] });
  const requestRef = useRef(0);

  const reload = useCallback(async () => {
    const request = ++requestRef.current;
    let next: CodeAnalysisState;
    try {
      next = { loading: false, error: null, points: workspacePath ? await loadPoints() : [] };
    } catch (error) {
      next = { loading: false, error: String(error), points: [] };
    }
    // A slow answer for an older request never replaces a newer one.
    if (request === requestRef.current) setData(next);
  }, [workspacePath]);
  const cancel = useCallback(() => {
    requestRef.current += 1;
  }, []);

  useBrainReload(reload, cancel);
  return data;
}

/** The head of each milestone snapshot, oldest first. Empty while it loads and when there are no snapshots. */
export function useCodeHistory(): CodeSnapshotHead[] {
  const { state } = useWorkspace();
  const workspacePath = state.currentWorkspace?.path ?? null;
  const [heads, setHeads] = useState<CodeSnapshotHead[]>([]);
  const requestRef = useRef(0);

  const reload = useCallback(async () => {
    const request = ++requestRef.current;
    let next: CodeSnapshotHead[] = [];
    try {
      if (workspacePath) next = (await commands.getCodeHistory()) ?? [];
    } catch {
      next = [];
    }
    if (request === requestRef.current) setHeads(Array.isArray(next) ? next : []);
  }, [workspacePath]);
  const cancel = useCallback(() => {
    requestRef.current += 1;
  }, []);

  useBrainReload(reload, cancel);
  return heads;
}
