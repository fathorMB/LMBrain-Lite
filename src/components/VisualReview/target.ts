// A link from another page (Pulse, Roadmap) can ask the Visual review page to
// open at a milestone. The page takes the request when it renders.

let target: string | null = null;

/** Asks the Visual review page to open at `milestone`. Call it before the navigation. */
export function setVisualReviewTarget(milestone: string | null): void {
  target = milestone;
}

/** The pending request, if there is one. The call removes it. */
export function takeVisualReviewTarget(): string | null {
  const value = target;
  target = null;
  return value;
}
