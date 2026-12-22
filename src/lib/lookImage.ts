declare global {
  interface Window {
    /** Dev mock only: the base URL for sample look pictures. */
    __LMBRAIN_LOOK_BASE__?: string;
  }
}

export type LookMediaType = "image" | "sound" | "video";

/** How a page shows a file of `look/`: the evidence of an audio or feel task can be a sound or a video (#114). */
export function lookMediaType(path: string): LookMediaType {
  if (/\.(wav|mp3|ogg|oga|opus|flac|m4a)$/i.test(path)) return "sound";
  if (/\.(mp4|m4v|webm)$/i.test(path)) return "video";
  return "image";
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
