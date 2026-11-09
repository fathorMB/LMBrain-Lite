// A link from another page (Pulse, Roadmap) can ask the Code analysis page
// to open at a milestone. The page takes the request when it has its data.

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
