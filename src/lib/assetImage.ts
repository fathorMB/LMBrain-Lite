declare global {
  interface Window {
    /** Dev mock only: the base URL for sample asset previews. */
    __LMBRAIN_ASSET_BASE__?: string;
  }
}

/** The URL of a preview picture of the asset manifest. The app serves only a listed preview. */
export function assetImageUrl(path: string, userAgent: string = navigator.userAgent): string {
  const normalized = path.replace(/\\/g, "/").replace(/^\/+/, "");
  const encoded = normalized.split("/").map(encodeURIComponent).join("/");
  const mockBase = typeof window !== "undefined" ? window.__LMBRAIN_ASSET_BASE__ : undefined;
  if (mockBase) return `${mockBase}${encoded}`;
  return /windows|win32|win64/i.test(userAgent) ? `http://lmbrain-asset.localhost/${encoded}` : `lmbrain-asset://localhost/${encoded}`;
}
