import { useEffect, useState, type CSSProperties, type ReactNode } from "react";
import { getDesignMockupDetails } from "../../lib/commands";
import type { DesignTheme } from "../../lib/designPreview";
import { MarkdownRenderer } from "../../lib/markdown";
import type { DesignMockup, DesignMockupDetails } from "../../types";
import { Icon } from "../Shared/Icon";
import { DetailDrawer, EmptyState, Skeleton, useElementSize } from "../Viz";
import { PREVIEW_SANDBOX, THUMB_HEIGHT, THUMB_WIDTH, changedLabel, entryFile, formatBytes, frameScale, localStamp, mockupDescription, mockupTitle, previewSrc, type Device, type Zoom } from "./model";

/** A live thumbnail: the mockup at 1280 × 800, scaled to the card and loaded lazily. */
function MockupThumb({ mockup, theme }: { mockup: DesignMockup; theme: DesignTheme | undefined }) {
  const [ref, size] = useElementSize<HTMLDivElement>();
  const scale = size.width > 0 ? size.width / THUMB_WIDTH : 0;
  return (
    <div ref={ref} className="lt-design-thumb" aria-hidden="true">
      {scale > 0 && (
        <iframe
          key={`${mockup.entry_path}:${theme ?? "auto"}`}
          title={`Thumbnail of ${mockupTitle(mockup)}`}
          src={previewSrc(mockup, theme)}
          sandbox={PREVIEW_SANDBOX}
          loading="lazy"
          tabIndex={-1}
          style={{ width: THUMB_WIDTH, height: THUMB_HEIGHT, transform: `scale(${scale})`, colorScheme: theme }}
        />
      )}
    </div>
  );
}

export function MockupCard({
  mockup,
  theme,
  picked,
  pickDisabled,
  onOpen,
  onTogglePick,
}: {
  mockup: DesignMockup;
  theme: DesignTheme | undefined;
  picked: boolean;
  pickDisabled: boolean;
  onOpen: () => void;
  onTogglePick: () => void;
}) {
  const title = mockupTitle(mockup);
  const description = mockupDescription(mockup);
  const changed = changedLabel(mockup);
  return (
    <article className={["lt-design-card", picked ? "is-picked" : ""].filter(Boolean).join(" ")}>
      <MockupThumb mockup={mockup} theme={theme} />
      <span className="lt-design-card-entry" aria-hidden="true">
        <Icon name="html" size={11} /> {entryFile(mockup)}
      </span>
      <div className="lt-design-card-body">
        <h3>
          <button type="button" className="lt-design-card-open" onClick={onOpen} aria-label={`Open ${title}, entry ${entryFile(mockup)}`}>
            {title}
          </button>
        </h3>
        {description && <p className="lt-design-card-desc">{description}</p>}
        <div className="lt-design-card-meta">
          {mockup.group && <span className="lt-chip lt-design-group">{mockup.group}</span>}
          {changed && <span>{changed}</span>}
          <span>{mockup.file_count === 1 ? "1 file" : `${mockup.file_count} files`}</span>
          {mockup.themes.length > 0 && (
            <span className="lt-design-themes">
              {mockup.themes.map((value) => (
                <Icon key={value} name={value === "dark" ? "dark_mode" : "light_mode"} size={11} />
              ))}
              <span className="lt-viz-sr">Themes: {mockup.themes.join(", ")}</span>
            </span>
          )}
        </div>
      </div>
      <button
        type="button"
        className="lt-design-pick"
        aria-pressed={picked}
        disabled={pickDisabled && !picked}
        onClick={onTogglePick}
        aria-label={picked ? `Remove ${title} from Compare` : `Add ${title} to Compare`}
        title={pickDisabled && !picked ? "Compare takes two mockups" : undefined}
      >
        <Icon name={picked ? "check" : "compare"} size={13} />
        <span>{picked ? "Picked" : "Compare"}</span>
      </button>
    </article>
  );
}

export function GallerySkeleton() {
  return (
    <div className="lt-design-grid" role="status" aria-label="Loading the design mockups">
      {[0, 1, 2].map((index) => (
        <div key={index} className="lt-design-card lt-design-card--skeleton">
          <Skeleton variant="block" height={150} />
          <div className="lt-design-card-body">
            <Skeleton lines={2} />
          </div>
        </div>
      ))}
    </div>
  );
}

/**
 * A device frame with the mockup at the device size, scaled into the stage.
 * The frame changes size with a transition of `--dur-2`.
 */
export function DeviceFrame({
  device,
  zoom,
  stage,
  label,
  children,
}: {
  device: Device;
  zoom: Zoom;
  stage: { width: number; height: number };
  label: string;
  children: (style: CSSProperties) => ReactNode;
}) {
  // The gutter keeps room for the bezel, the padding and the caption.
  const scale = frameScale(device, stage, zoom, device.id === "desktop" ? 64 : 92);
  const style = { "--frame-w": `${Math.round(device.width * scale)}px`, "--frame-h": `${Math.round(device.height * scale)}px` } as CSSProperties;
  return (
    <figure className={`lt-design-device lt-design-device--${device.id}`} style={style} aria-label={`${label}, ${device.label} ${device.width} × ${device.height}, ${Math.round(scale * 100)}%`}>
      <div className="lt-design-screen">{children({ width: device.width, height: device.height, transform: `scale(${scale})` })}</div>
      <figcaption className="lt-design-device-cap">
        {device.label} · {device.width} × {device.height} · {Math.round(scale * 100)}%
      </figcaption>
    </figure>
  );
}

export function PreviewFrame({ mockup, theme, style, title }: { mockup: DesignMockup; theme: DesignTheme | undefined; style: CSSProperties; title?: string }) {
  return <iframe key={`${mockup.entry_path}:${theme ?? "auto"}`} title={title ?? "Design mockup preview"} sandbox={PREVIEW_SANDBOX} src={previewSrc(mockup, theme)} className="lt-design-iframe" style={{ ...style, colorScheme: theme }} />;
}

/** The stage measures itself and gives the size to its device frames. */
export function Stage({ className, children }: { className?: string; children: (size: { width: number; height: number }) => ReactNode }) {
  const [ref, size] = useElementSize<HTMLDivElement>();
  return (
    <div ref={ref} className={["lt-design-stage", className].filter(Boolean).join(" ")}>
      {children(size)}
    </div>
  );
}

function useMockupDetails(path: string) {
  const [state, setState] = useState<{ path: string; details: DesignMockupDetails | null; error: string | null }>({ path: "", details: null, error: null });
  useEffect(() => {
    let alive = true;
    getDesignMockupDetails(path)
      .then((details) => {
        if (alive) setState({ path, details, error: null });
      })
      .catch((reason: unknown) => {
        if (alive) setState({ path, details: null, error: reason instanceof Error ? reason.message : String(reason) });
      });
    return () => {
      alive = false;
    };
  }, [path]);
  return state.path === path ? state : { path, details: null, error: null };
}

/** The metadata side panel: the manifest, the README rendered, and the files. */
export function MetadataPanel({ mockup, onClose }: { mockup: DesignMockup; onClose: () => void }) {
  const { details, error } = useMockupDetails(mockup.path);
  const loading = !details && !error;
  const body = (content: ReactNode) => (loading ? <Skeleton lines={4} label="Loading the details" /> : error ? <p className="lt-critbox" role="alert">{error}</p> : content);

  const facts: Array<[string, ReactNode]> = [
    ["Kind", mockup.kind === "package" ? "Package" : "Single HTML file"],
    ["Entry", <code key="entry">{mockup.entry_path}</code>],
    ["Size", formatBytes(Number(mockup.size))],
    ["Changed", mockup.modified_at ? `${changedLabel(mockup)} · ${localStamp(mockup.modified_at)}` : "—"],
    ["Group", mockup.group ?? "—"],
    ["Themes", mockup.themes.length > 0 ? mockup.themes.join(", ") : "its own default"],
  ];

  return (
    <DetailDrawer
      className="lt-design-drawer"
      title={mockupTitle(mockup)}
      subtitle={mockupDescription(mockup) ?? undefined}
      ariaLabel="Mockup details"
      onClose={onClose}
      tabs={[
        {
          id: "manifest",
          label: "Manifest",
          content: (
            <>
              <dl className="lt-design-facts">
                {facts.map(([term, value]) => (
                  <div key={term}>
                    <dt>{term}</dt>
                    <dd>{value}</dd>
                  </div>
                ))}
              </dl>
              {body(
                details?.manifest ? (
                  <>
                    {!details.manifest_valid && <p className="lt-critbox">manifest.json is not valid JSON. The app uses the folder name.</p>}
                    <pre className="lt-design-code" aria-label="manifest.json">
                      {details.manifest}
                    </pre>
                  </>
                ) : (
                  <p className="lt-dim">No manifest.json. Add one with title, description, group and themes.</p>
                ),
              )}
            </>
          ),
        },
        {
          id: "readme",
          label: "README",
          content: body(details?.readme ? <MarkdownRenderer className="lt-design-readme" content={details.readme} /> : <p className="lt-dim">No README.md in this mockup.</p>),
        },
        {
          id: "files",
          label: details ? `Files · ${details.files.length}${details.files_truncated ? "+" : ""}` : "Files",
          content: body(
            <ul className="lt-design-files" aria-label="Files of the mockup">
              {details?.files.map((file) => (
                <li key={file.path}>
                  <Icon name={file.path.endsWith(".html") ? "html" : file.path.endsWith(".md") ? "article" : "folder"} size={12} />
                  <code>{file.path}</code>
                  <span>{formatBytes(file.size)}</span>
                </li>
              ))}
              {details?.files_truncated && <li className="lt-dim">More files are not shown.</li>}
            </ul>,
          ),
        },
      ]}
    />
  );
}

/** The empty page: what a mockup is and how the lead adds one. */
export function DesignEmpty() {
  return (
    <EmptyState
      className="lt-design-empty"
      illustration={<EmptyArt />}
      title="No design mockups yet"
      hint={
        <>
          A mockup is a self-contained HTML page under <code>.lmbrain-lite/design/</code>. Ask the lead to make one for a decision, or add it yourself:
        </>
      }
      action={
        <ol className="lt-design-steps">
          <li>
            Make a folder, for example <code>design/checkout-a/</code>.
          </li>
          <li>
            Put the page in <code>index.html</code>, with its CSS, scripts and images next to it.
          </li>
          <li>
            Optional: a <code>manifest.json</code> with <code>title</code>, <code>description</code>, <code>group</code> (the variants of one decision) and <code>themes</code>, and a <code>README.md</code> with the context.
          </li>
        </ol>
      }
    />
  );
}

function EmptyArt() {
  return (
    <svg viewBox="0 0 120 80" width="120" height="80" className="lt-design-empty-art">
      <rect x="8" y="10" width="64" height="44" rx="5" className="frame" />
      <rect x="8" y="10" width="64" height="9" rx="5" className="bar" />
      <rect x="15" y="25" width="26" height="4" rx="2" className="line" />
      <rect x="15" y="33" width="44" height="4" rx="2" className="line dim" />
      <rect x="15" y="41" width="34" height="4" rx="2" className="line dim" />
      <rect x="82" y="22" width="30" height="50" rx="5" className="frame" />
      <rect x="87" y="30" width="20" height="4" rx="2" className="line" />
      <rect x="87" y="38" width="14" height="4" rx="2" className="line dim" />
      <circle cx="97" cy="66" r="2" className="bar" />
    </svg>
  );
}
