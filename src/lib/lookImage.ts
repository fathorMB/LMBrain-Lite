declare global {
  interface Window {
    /** Dev mock only: the base URL for sample look pictures. */
    __LMBRAIN_LOOK_BASE__?: string;
  }
}

export function lookImageUrl(path: string, userAgent: string = navigator.userAgent): string {
  const normalized = path.replace(/\\/g, "/").replace(/^\/+/, "");
  const encoded = normalized.split("/").map(encodeURIComponent).join("/");
  const mockBase = typeof window !== "undefined" ? window.__LMBRAIN_LOOK_BASE__ : undefined;
  if (mockBase) return `${mockBase}${encoded}`;
  return /windows|win32|win64/i.test(userAgent)
    ? `http://lmbrain-look.localhost/${encoded}`
    : `lmbrain-look://localhost/${encoded}`;
}
