import type { CSSProperties } from "react";

const PATHS: Record<string, string> = {
  logo: '<g transform="scale(.75)"><path d="M16 3 L28 9.5 V22.5 L16 29 L4 22.5 V9.5 Z"/><path d="M16 3 V29 M4 9.5 L28 22.5 M28 9.5 L4 22.5" opacity=".45"/><circle cx="16" cy="16" r="3.2" fill="currentColor" stroke="none"/></g>',
  download: '<path d="M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5"/>',
  content_copy: '<rect x="8" y="8" width="13" height="13" rx="2"/><path d="M16 8V3H3v13h5"/>',
  open_in_new: '<path d="M14 3h7v7m0-7L10 14M10 3H3v18h18v-7"/>',
  shield: '<path d="m12 3 9 4v6c0 5-9 9-9 9S3 18 3 13V7z"/>',
  visibility: '<path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>',
  visibility_off: '<path d="m3 3 18 18M9 5c7-2 13 7 13 7a22 22 0 0 1-4 4M6 6a23 23 0 0 0-4 6s4 7 10 7c2 0 4-1 5-2"/>',
  article: '<path d="M5 3h10l4 4v14H5zM15 3v5h4M8 12h8M8 16h6"/>',
  html: '<path d="m8 6-6 6 6 6m8-12 6 6-6 6M14 3l-4 18"/>',
  key: '<circle cx="8" cy="8" r="5"/><path d="m12 12 9 9m-5-5 3-3m-1 5 3-3"/>',
  call_merge: '<path d="M5 21v-3c0-5 7-3 7-9V3m-4 4 4-4 4 4M19 21v-3c0-4-7-3-7-9"/>',
  check_circle: '<circle cx="12" cy="12" r="9"/><path d="m7 12 3 3 7-7"/>',
  error: '<circle cx="12" cy="12" r="9"/><path d="M12 6v7m0 4h.01"/>',
  hourglass_bottom: '<path d="M5 3h14M5 21h14M7 3v4l10 10v4M17 3v4L7 17v4"/>',
  cancel: '<circle cx="12" cy="12" r="9"/><path d="m8 8 8 8m0-8-8 8"/>',
  skip_next: '<path d="m5 4 11 8-11 8zM19 4v16"/>',
  remove: '<path d="M5 12h14"/>',
  history: '<circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 3"/>',
  pending: '<circle cx="12" cy="12" r="9"/><path d="M7 12h.01M12 12h.01M17 12h.01"/>',
  help: '<circle cx="12" cy="12" r="9"/><path d="M9 8a3 3 0 0 1 6 0c0 2-3 3-3 5m0 4h.01"/>',
  link: '<path d="m10 14 4-4M8 16l-2 2a4 4 0 0 1-6-6l5-5a4 4 0 0 1 6 0m2 1 2-2a4 4 0 0 1 6 6l-5 5a4 4 0 0 1-6 0"/>',
  maximize: '<rect x="4" y="4" width="16" height="16"/>',
  restore: '<path d="M8 3h13v13M3 8h13v13H3z"/>',
  pulse: '<path d="M3 12h4l3-8 4 16 3-8h4"/>',
  wiki: '<path d="M4 19V5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2z"/><path d="M4 19a2 2 0 0 0 2 2h13"/>',
  memory: '<path d="M5 4h14v16H5z"/><path d="M8 8h8M8 12h8M8 16h5"/><path d="m16 16 1.5 1.5L21 14"/>',
  roadmap: '<path d="M4 20V4M4 5h12l-2 3 2 3H4"/>',
  dreams: '<path d="M21 13A8 8 0 1 1 11 3a6 6 0 0 0 10 10z"/>',
  feedback: '<path d="M21 12a8 8 0 0 1-11.5 7.2L4 21l1.8-5.5A8 8 0 1 1 21 12z"/>',
  design: '<path d="m12 3 9 5-9 5-9-5 9-5z"/><path d="m3 13 9 5 9-5"/>',
  mcp: '<rect x="3" y="3" width="8" height="8" rx="1.5"/><rect x="13" y="13" width="8" height="8" rx="1.5"/><path d="M11 7h4a2 2 0 0 1 2 2v4"/>',
  repository: '<circle cx="6" cy="6" r="2.5"/><circle cx="6" cy="18" r="2.5"/><circle cx="18" cy="8" r="2.5"/><path d="M6 8.5v7M18 10.5c0 4-12 2-12 5"/>',
  environment: '<path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1"/><circle cx="12" cy="12" r="3.5"/>',
  skills: '<path d="M4 7h16M4 12h10M4 17h16"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
  leave: '<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
  branch: '<circle cx="6" cy="6" r="2.5"/><circle cx="6" cy="18" r="2.5"/><path d="M6 8.5v7"/>',
  refresh: '<path d="M21 12a9 9 0 1 1-2.6-6.4"/><path d="M21 3v6h-6"/>',
  folder: '<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  check: '<path d="m5 12 5 5 9-10"/>',
  bang: '<path d="M12 6v7M12 17h.01"/>',
  up: '<path d="m6 15 6-6 6 6"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  right: '<path d="m9 6 6 6-6 6"/>',
  arrow: '<path d="M5 12h14M13 6l6 6-6 6"/>',
  switch: '<path d="M7 7h10M7 12h10M7 17h6"/><path d="m16 15 3 2-3 2"/>',
  warning: '<path d="M12 9v4M12 17h.01M10.3 3.9 2.6 17.2A2 2 0 0 0 4.3 20h15.4a2 2 0 0 0 1.7-2.8L13.7 3.9a2 2 0 0 0-3.4 0z"/>',
  close: '<path d="M6 6l12 12M18 6 6 18"/>',
  lock: '<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>',
  hex: '<path d="M12 3 21 8v8l-9 5-9-5V8z"/>',
  insights: '<path d="M4 20V10M10 20V4M16 20v-8M22 20H2"/>',
  code_analysis: '<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M3 10h11M14 3v18M14 15h7"/>',
  performance: '<path d="M4 17a8 8 0 1 1 16 0"/><path d="m12 17 4-6"/><circle cx="12" cy="17" r="1.5"/>',
  assets: '<path d="m12 3 8 4.5v9L12 21l-8-4.5v-9z"/><path d="m4 7.5 8 4.5 8-4.5M12 12v9"/>',
  play: '<path d="M7 4.5v15l12-7.5z"/>',
  pause: '<path d="M8 5v14M16 5v14"/>',
  palette: '<path d="M12 3a9 9 0 1 0 0 18c1.4 0 2-1 2-2 0-1.5-1.5-2-1-3.5.4-1 1.5-1.5 3-1.5h1.5A3.5 3.5 0 0 0 21 10.5C21 6.4 17 3 12 3z"/><circle cx="7.5" cy="11" r="1.2"/><circle cx="10" cy="7" r="1.2"/><circle cx="15" cy="7" r="1.2"/>',
  scenes: '<rect x="3" y="8" width="18" height="13" rx="1.5"/><path d="m3 8 2.5-5 16 3-1 2M8 3.5l-1.5 4M13.5 4.5 12 8M8 13h8"/>',
  star: '<path d="m12 3 2.8 5.7 6.2.9-4.5 4.4 1 6.2L12 17.3 6.5 20.2l1-6.2L3 9.6l6.2-.9z"/>',
};

PATHS.hourglass_top = PATHS.hourglass_bottom!;
PATHS.design_services = PATHS.design!;
PATHS.progress_activity = PATHS.refresh!;
PATHS.system_update_alt = PATHS.download!;
PATHS.folder_special = PATHS.folder!;
PATHS.folder_open = PATHS.folder!;
PATHS.chevron_right = PATHS.right!;
PATHS.expand_more = PATHS.down!;
PATHS.device_desktop = '<rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>';
PATHS.device_tablet = '<rect x="5" y="2" width="14" height="20" rx="2"/><path d="M11 18h2"/>';
PATHS.device_mobile = '<rect x="7" y="2" width="10" height="20" rx="2"/><path d="M11 18h2"/>';
PATHS.compare = '<rect x="3" y="4" width="8" height="16" rx="1.5"/><rect x="13" y="4" width="8" height="16" rx="1.5"/>';
PATHS.light_mode = '<circle cx="12" cy="12" r="4"/><path d="M12 2v2m0 16v2M4.9 4.9l1.4 1.4m11.4 11.4 1.4 1.4M2 12h2m16 0h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"/>';
PATHS.dark_mode = '<path d="M20 15A8 8 0 1 1 9 4a7 7 0 0 0 11 11z"/>';
PATHS.grid_view = '<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>';
PATHS.arrow_downward = PATHS.down!;
PATHS.cycle = PATHS.refresh!;
PATHS.schema = PATHS.repository!;
PATHS.edit_document = PATHS.article!;
PATHS.description = PATHS.article!;
PATHS.check_circle_outline = PATHS.check_circle!;
PATHS.link_off = PATHS.link!;
PATHS.arrow_back = PATHS.leave!;

export type IconName = keyof typeof PATHS;

export function Icon({ name, size = 16, style, className, dragRegion }: { name: IconName | string; size?: number; style?: CSSProperties; className?: string; dragRegion?: boolean }) {
  const d = PATHS[name] ?? PATHS.hex ?? "";
  return (
    <svg
      data-tauri-drag-region={dragRegion ? "" : undefined}
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill="none"
      stroke="currentColor"
      strokeWidth={1.8}
      strokeLinecap="round"
      strokeLinejoin="round"
      data-icon={name}
      aria-hidden="true"
      className={className}
      style={{ flex: "none", ...style }}
      dangerouslySetInnerHTML={{ __html: d }}
    />
  );
}
