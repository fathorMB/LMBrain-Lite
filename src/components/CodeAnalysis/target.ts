// A link from another page (Pulse, Roadmap, Dream Journal) can ask the Code
// analysis page to open at a milestone, or with the details of a file. The
// page takes the request when it has its data.

let target: string | null = null;

/** Asks the Code analysis page to open at `milestone`. Call it before the navigation. */
export function setCodeAnalysisTarget(milestone: string | null): void {
  target = milestone;
}

/** The pending request, if there is one. The call removes it. */
export function takeCodeAnalysisTarget(): string | null {
  const value = target;
  target = null;
  return value;
}

let fileTarget: string | null = null;

/** Asks the Code analysis page to open with the details of `path` (#44). Call it before the navigation. */
export function setCodeAnalysisFile(path: string | null): void {
  fileTarget = path;
}

/** The pending file request, if there is one. The call removes it. */
export function takeCodeAnalysisFile(): string | null {
  const value = fileTarget;
  fileTarget = null;
  return value;
}
