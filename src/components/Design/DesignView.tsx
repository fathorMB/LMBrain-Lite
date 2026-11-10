import "./DesignView.css";
import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { getDesignMockups } from "../../lib/commands";
import type { DesignTheme } from "../../lib/designPreview";
import type { DesignMockup } from "../../types";
import { useWorkspace } from "../../hooks/useWorkspace";
import { RefreshButton } from "../RefreshButton";
import { Icon } from "../Shared/Icon";
import { CHIP_ALL, ChipFilter, EmptyState, KpiTile } from "../Viz";
import { DesignEmpty, DeviceFrame, GallerySkeleton, MetadataPanel, MockupCard, PreviewFrame, Stage } from "./DesignParts";
import {
  DEVICES,
  ZOOMS,
  canToggleTheme,
  comparePartner,
  deviceOf,
  groupCounts,
  matchesQuery,
  mockupTitle,
  parseZoom,
  previewSrc,
  sortMockups,
  themeFor,
  zoomLabel,
  type DeviceId,
  type Zoom,
} from "./model";

type Mode = { kind: "gallery" } | { kind: "view"; id: string } | { kind: "compare"; a: string; b: string };
type Mix = "side" | "onion";

const AUTO = "auto";
const themeOptions = [
  { value: AUTO, label: "Own default" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];
const deviceOptions = DEVICES.map((device) => ({ value: device.id, label: device.label }));
const zoomOptions = ZOOMS.map((zoom) => ({ value: String(zoom), label: zoomLabel(zoom) }));

/** Design (#46): a live gallery of the HTML mockups, a viewer with device frames, and Compare. Read-only. */
export function DesignView() {
  const { showToast } = useWorkspace();
  const [mockups, setMockups] = useState<DesignMockup[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [mode, setMode] = useState<Mode>({ kind: "gallery" });
  const [query, setQuery] = useState("");
  const [group, setGroup] = useState(CHIP_ALL);
  const [theme, setTheme] = useState<DesignTheme | null>(null);
  const [picks, setPicks] = useState<string[]>([]);
  const [device, setDevice] = useState<DeviceId>("desktop");
  const [zoom, setZoom] = useState<Zoom>("fit");
  const [detailsOpen, setDetailsOpen] = useState(true);
  const [mix, setMix] = useState<Mix>("side");
  const [onion, setOnion] = useState(50);

  const load = useCallback(async () => {
    try {
      const items = await getDesignMockups();
      setMockups(sortMockups(items));
      setError(null);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "The design mockups could not be loaded.");
      setMockups((previous) => previous ?? []);
    }
  }, []);

  useEffect(() => {
    let alive = true;
    getDesignMockups()
      .then((items) => {
        if (alive) setMockups(sortMockups(items));
      })
      .catch((reason: unknown) => {
        if (!alive) return;
        setError(reason instanceof Error ? reason.message : "The design mockups could not be loaded.");
        setMockups([]);
      });
    return () => {
      alive = false;
    };
  }, []);

  const refresh = async () => {
    setRefreshing(true);
    await load();
    setRefreshing(false);
  };

  const all = mockups ?? [];
  const byId = (id: string) => all.find((mockup) => mockup.id === id) ?? null;
  const groups = groupCounts(all);
  const themeAware = all.filter(canToggleTheme).length;
  const shown = all.filter((mockup) => matchesQuery(mockup, query) && (group === CHIP_ALL || mockup.group === group));
  const pickedMockups = picks.map(byId).filter((mockup): mockup is DesignMockup => mockup !== null);

  const openCompare = (a: string, b: string | null) => {
    if (!b) return;
    setMode({ kind: "compare", a, b });
  };

  const togglePick = (id: string) => {
    setPicks((previous) => (previous.includes(id) ? previous.filter((value) => value !== id) : previous.length >= 2 ? previous : [...previous, id]));
  };

  const copyPath = async (path: string) => {
    try {
      await navigator.clipboard.writeText(path);
      showToast("Path copied.");
    } catch {
      showToast("The clipboard is not available.");
    }
  };

  const viewerControls = (mockup: DesignMockup | null) => (
    <>
      <ChipFilter label="Device" hideLabel value={device} onChange={(value) => setDevice(value as DeviceId)} options={deviceOptions} />
      <ChipFilter label="Zoom" hideLabel value={String(zoom)} onChange={(value) => setZoom(parseZoom(value))} options={zoomOptions} />
      {mockup && canToggleTheme(mockup) && <ChipFilter label="Theme" hideLabel value={theme ?? AUTO} onChange={(value) => setTheme(value === AUTO ? null : (value as DesignTheme))} options={themeOptions} />}
    </>
  );

  if (mockups === null) {
    return (
      <div className="lt-design">
        <div className="lt-design-main">
          <GallerySkeleton />
        </div>
      </div>
    );
  }

  if (mode.kind === "view") {
    const mockup = byId(mode.id);
    if (mockup) {
      return (
        <Viewer
          mockup={mockup}
          theme={themeFor(mockup, theme)}
          device={deviceOf(device)}
          zoom={zoom}
          controls={viewerControls(mockup)}
          detailsOpen={detailsOpen}
          onToggleDetails={() => setDetailsOpen((open) => !open)}
          onBack={() => setMode({ kind: "gallery" })}
          onCompare={all.length > 1 ? () => openCompare(mockup.id, comparePartner(all, mockup.id)) : undefined}
          onCopyPath={() => void copyPath(mockup.entry_path)}
        />
      );
    }
  }

  if (mode.kind === "compare") {
    const a = byId(mode.a);
    const b = byId(mode.b);
    if (a && b) {
      const themed = canToggleTheme(a) ? a : canToggleTheme(b) ? b : null;
      return (
        <div className="lt-design lt-design--compare">
          <div className="lt-design-main lt-design-main--fill">
            <header className="lt-design-toolbar">
              <button type="button" className="lt-btn lt-btn--ghost" onClick={() => setMode({ kind: "gallery" })}>
                <Icon name="grid_view" size={14} /> Gallery
              </button>
              <div className="lt-design-pair" role="group" aria-label="Mockups to compare">
                <MockupSelect label="A" value={a.id} mockups={all} onChange={(id) => setMode({ ...mode, a: id })} />
                <button type="button" className="lt-btn lt-btn--ghost lt-btn--icon" aria-label="Swap A and B" title="Swap A and B" onClick={() => setMode({ kind: "compare", a: b.id, b: a.id })}>
                  <Icon name="switch" size={14} />
                </button>
                <MockupSelect label="B" value={b.id} mockups={all} onChange={(id) => setMode({ ...mode, b: id })} />
              </div>
              <ChipFilter
                label="Compare mode"
                hideLabel
                value={mix}
                onChange={(value) => setMix(value as Mix)}
                options={[
                  { value: "side", label: "Side by side" },
                  { value: "onion", label: "Onion skin" },
                ]}
              />
              {viewerControls(themed)}
            </header>
            {mix === "side" ? (
              <div className="lt-design-side">
                {(
                  [
                    ["A", a],
                    ["B", b],
                  ] as const
                ).map(([tag, item]) => (
                  <section key={tag} className="lt-design-side-pane" aria-label={`${tag}: ${mockupTitle(item)}`}>
                    <div className="lt-design-side-title">
                      <span className={`lt-design-tag lt-design-tag--${tag.toLowerCase()}`}>{tag}</span> {mockupTitle(item)}
                    </div>
                    <Stage>
                      {(stage) => (
                        <DeviceFrame device={deviceOf(device)} zoom={zoom} stage={stage} label={mockupTitle(item)}>
                          {(style) => <PreviewFrame mockup={item} theme={themeFor(item, theme)} style={style} title={`${tag} preview: ${mockupTitle(item)}`} />}
                        </DeviceFrame>
                      )}
                    </Stage>
                  </section>
                ))}
              </div>
            ) : (
              <div className="lt-design-onion">
                <div className="lt-design-onion-bar">
                  <span className="lt-design-tag lt-design-tag--a">A</span>
                  <input type="range" min={0} max={100} value={onion} onChange={(event) => setOnion(Number(event.target.value))} aria-label="Onion skin: the opacity of B over A" aria-valuetext={`B at ${onion}%`} />
                  <span className="lt-design-tag lt-design-tag--b">B</span>
                  <span className="lt-dim">B at {onion}%</span>
                </div>
                <Stage>
                  {(stage) => (
                    <DeviceFrame device={deviceOf(device)} zoom={zoom} stage={stage} label={`${mockupTitle(a)} under ${mockupTitle(b)}`}>
                      {(style) => (
                        <>
                          <PreviewFrame mockup={a} theme={themeFor(a, theme)} style={style} title={`A preview: ${mockupTitle(a)}`} />
                          <div className="lt-design-onion-top" style={{ opacity: onion / 100 }}>
                            <PreviewFrame mockup={b} theme={themeFor(b, theme)} style={style} title={`B preview: ${mockupTitle(b)}`} />
                          </div>
                        </>
                      )}
                    </DeviceFrame>
                  )}
                </Stage>
              </div>
            )}
          </div>
        </div>
      );
    }
  }

  return (
    <div className="lt-design">
      <div className="lt-design-main">
        <header className="lt-design-head">
          <div className="lt-design-notice">
            <Icon name="visibility" size={14} />
            <span>Read-only. The mockups run in a sandbox, from the files under .lmbrain-lite/design/.</span>
          </div>
          <div className="lt-design-actions" role="group" aria-label="Design actions">
            {pickedMockups.length > 0 && (
              <button type="button" className="lt-btn lt-btn--primary" disabled={pickedMockups.length < 2} onClick={() => openCompare(picks[0]!, picks[1] ?? null)}>
                <Icon name="compare" size={14} /> Compare {pickedMockups.length}/2
              </button>
            )}
            <RefreshButton onClick={refresh} loading={refreshing} />
          </div>
        </header>
        {error && all.length > 0 && (
          <div className="lt-critbox" role="alert">
            {error}
          </div>
        )}

        {error && all.length === 0 ? (
          <div role="alert">
            <EmptyState illustration={<Icon name="error" size={28} />} title="The design mockups could not be loaded" hint={error} />
          </div>
        ) : all.length === 0 ? (
          <DesignEmpty />
        ) : (
          <>
            <div className="lt-design-kpis">
              <KpiTile label="Mockups" value={all.length} hint={`${all.filter((mockup) => mockup.kind === "package").length} packages`} />
              <KpiTile label="Variant groups" value={groups.length} color="var(--violet)" hint={groups.length > 0 ? "ready to compare" : "set group in manifest.json"} />
              <KpiTile label="Light and dark" value={themeAware} color="var(--good)" hint="mockups with both themes" />
            </div>
            <div className="lt-design-filters">
              <label className="lt-design-search">
                <Icon name="search" size={13} />
                <input type="search" value={query} placeholder="Search mockups…" aria-label="Search the mockups" onChange={(event) => setQuery(event.target.value)} />
              </label>
              {groups.length > 0 && <ChipFilter label="Group" value={group} onChange={setGroup} allLabel="All" allCount={all.length} options={groups.map(([value, count]) => ({ value, count }))} />}
              {themeAware > 0 && <ChipFilter label="Theme" value={theme ?? AUTO} onChange={(value) => setTheme(value === AUTO ? null : (value as DesignTheme))} options={themeOptions} />}
            </div>
            {shown.length === 0 ? (
              <EmptyState compact title="No mockups match" hint="Change the search or the group." />
            ) : (
              <div className="lt-design-grid lt-stagger" aria-label={`${shown.length} mockups`}>
                {shown.map((mockup) => (
                  <MockupCard
                    key={mockup.id}
                    mockup={mockup}
                    theme={themeFor(mockup, theme)}
                    picked={picks.includes(mockup.id)}
                    pickDisabled={picks.length >= 2}
                    onOpen={() => setMode({ kind: "view", id: mockup.id })}
                    onTogglePick={() => togglePick(mockup.id)}
                  />
                ))}
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
}

function MockupSelect({ label, value, mockups, onChange }: { label: string; value: string; mockups: DesignMockup[]; onChange: (id: string) => void }) {
  return (
    <label className="lt-design-select">
      <span className={`lt-design-tag lt-design-tag--${label.toLowerCase()}`}>{label}</span>
      <select className="lt-input" value={value} aria-label={`Mockup ${label}`} onChange={(event) => onChange(event.target.value)}>
        {mockups.map((mockup) => (
          <option key={mockup.id} value={mockup.id}>
            {mockupTitle(mockup)}
            {mockup.group ? ` · ${mockup.group}` : ""}
          </option>
        ))}
      </select>
    </label>
  );
}

function Viewer({
  mockup,
  theme,
  device,
  zoom,
  controls,
  detailsOpen,
  onToggleDetails,
  onBack,
  onCompare,
  onCopyPath,
}: {
  mockup: DesignMockup;
  theme: DesignTheme | undefined;
  device: ReturnType<typeof deviceOf>;
  zoom: Zoom;
  controls: ReactNode;
  detailsOpen: boolean;
  onToggleDetails: () => void;
  onBack: () => void;
  onCompare?: () => void;
  onCopyPath: () => void;
}) {
  const backRef = useRef<HTMLButtonElement>(null);
  const src = previewSrc(mockup, theme);
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    backRef.current?.focus();
  }, [mockup.id]);

  useEffect(() => {
    let alive = true;
    // Surface handler-level failures (e.g. path rejected by the workspace
    // guard), which an <iframe> swallows into a blank frame. Transport-level
    // rejections are ignored: fetch support for custom schemes varies by
    // platform WebView, and the iframe itself may still load fine.
    fetch(src)
      .then((response) => {
        if (alive) setFailed(response.ok ? null : src);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [src]);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") onBack();
  };

  return (
    // Escape returns to the gallery from any control of the viewer.
    // eslint-disable-next-line jsx-a11y/no-static-element-interactions
    <div className="lt-design lt-design--viewer" onKeyDown={onKeyDown}>
      <div className="lt-design-main lt-design-main--fill">
        <header className="lt-design-toolbar">
          <button ref={backRef} type="button" className="lt-btn lt-btn--ghost" onClick={onBack}>
            <Icon name="grid_view" size={14} /> Gallery
          </button>
          <h2 className="lt-design-viewer-title">{mockupTitle(mockup)}</h2>
          {controls}
          <div className="lt-design-toolbar-end">
            {onCompare && (
              <button type="button" className="lt-btn" onClick={onCompare}>
                <Icon name="compare" size={14} /> Compare
              </button>
            )}
            <button type="button" className="lt-btn lt-btn--ghost lt-btn--icon" onClick={onCopyPath} aria-label="Copy the entry path" title="Copy the entry path">
              <Icon name="content_copy" size={14} />
            </button>
            <button type="button" className="lt-btn lt-btn--ghost" aria-pressed={detailsOpen} onClick={onToggleDetails}>
              <Icon name="article" size={14} /> Details
            </button>
          </div>
        </header>
        {failed === src ? (
          <EmptyState illustration={<Icon name="visibility_off" size={28} />} title="Preview unavailable for this design mockup." hint="The app could not read the entry file. Check that it is under .lmbrain-lite/design/." />
        ) : (
          <Stage>
            {(stage) => (
              <DeviceFrame device={device} zoom={zoom} stage={stage} label={mockupTitle(mockup)}>
                {(style) => <PreviewFrame mockup={mockup} theme={theme} style={style} />}
              </DeviceFrame>
            )}
          </Stage>
        )}
      </div>
      {detailsOpen && <MetadataPanel key={mockup.id} mockup={mockup} onClose={onToggleDetails} />}
    </div>
  );
}
