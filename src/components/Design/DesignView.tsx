import "./DesignView.css";
import { Icon } from "../Shared/Icon";
import { useEffect, useMemo, useState } from "react";
import { getDesignMockups } from "../../lib/commands";
import { designPreviewUrl } from "../../lib/designPreview";
import type { DesignMockup } from "../../types";

export function DesignView() {
  const [mockups, setMockups] = useState<DesignMockup[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    getDesignMockups()
      .then((items) => {
        if (!alive) return;
        setMockups(items);
        setSelectedId(items[0]?.id ?? null);
        setError(null);
      })
      .catch(() => {
        if (!alive) return;
        setError("Unable to load design mockups.");
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  const selected = useMemo(
    () => mockups.find((mockup) => mockup.id === selectedId) ?? null,
    [mockups, selectedId]
  );

  const previewSrc = selected ? designPreviewUrl(selected.entry_path) : null;

  useEffect(() => {
    if (!previewSrc) return;
    let alive = true;
    // Surface handler-level failures (e.g. path rejected by the workspace
    // guard), which an <iframe> swallows into a blank frame. Transport-level
    // rejections are ignored: fetch support for custom schemes varies by
    // platform WebView, and the iframe itself may still load fine.
    fetch(previewSrc)
      .then((response) => {
        if (alive && !response.ok) {
          setPreviewError("Preview unavailable for this design mockup.");
        }
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [previewSrc]);

  const handleSelectMockup = (id: string) => {
    setSelectedId(id);
    setPreviewError(null);
  };

  if (loading) {
    return <CenteredState icon="hourglass_top" title="Loading designs" />;
  }

  if (error) {
    return <CenteredState icon="error" title={error} />;
  }

  if (mockups.length === 0) {
    return (
      <CenteredState
        icon="design_services"
        title="No design mockups"
        description="Add self-contained HTML mockups under .lmbrain/design to review them here."
      />
    );
  }

  return (
    <div className="lt-design-view-1">
      <div
        className="lt-design-view-2"
      >
        <div
          className="lt-design-view-3"
        >
          Design Mockups
        </div>
        <div className="lt-design-view-4">
          {mockups.map((mockup) => (
            <button
              key={mockup.id}
              onClick={() => handleSelectMockup(mockup.id)}
              className={["lt-design-view-9", (selectedId === mockup.id ? "lt-design-view-5" : "lt-design-view-6"), (selectedId === mockup.id ? "lt-design-view-7" : "lt-design-view-8")].filter(Boolean).join(" ")}
            >
              <div className="lt-design-view-10">
                <Icon name={mockup.kind === "package" ? "folder_special" : "html"} size={18}
                  className="lt-design-view-11"
                 />
                <div className="lt-design-view-12">
                  <div className="lt-design-view-13">
                    {mockup.manifest_title || mockup.name}
                  </div>
                  <div
                    className="lt-design-view-14"
                  >
                    {mockup.entry_path}
                  </div>
                </div>
              </div>
              {mockup.summary && (
                <div
                  className="lt-design-view-15"
                >
                  {mockup.summary}
                </div>
              )}
            </button>
          ))}
        </div>
      </div>

      <div className="lt-design-view-16">
        {selected && (
          <div
            className="lt-design-view-17"
          >
            <div className="lt-design-view-12">
              <h1 className="lt-design-view-18">
                {selected.manifest_title || selected.name}
              </h1>
              <div
                className="lt-design-view-19"
              >
                <span>{selected.kind === "package" ? "package" : "html"}</span>
                <span>{formatBytes(Number(selected.size))}</span>
                {selected.modified && <span>{selected.modified}</span>}
                {selected.has_manifest && <span>manifest</span>}
                {selected.has_readme && <span>readme</span>}
              </div>
            </div>
            <button
              onClick={() => navigator.clipboard?.writeText(selected.entry_path)}
              className="lt-design-view-20"
              title="Copy entry path"
            >
              <Icon name="content_copy" size={16} />
              Copy path
            </button>
          </div>
        )}

        <div className="lt-design-view-21">
          <div
            className="lt-design-view-22"
          >
            {previewError ? (
              <CenteredState icon="visibility_off" title={previewError} light />
            ) : previewSrc ? (
              <iframe
                key={selected?.entry_path}
                title="Design mockup preview"
                sandbox="allow-scripts allow-forms allow-pointer-lock allow-same-origin"
                src={previewSrc}
                onError={() => setPreviewError("Preview unavailable for this design mockup.")}
                className="lt-design-view-23"
              />
            ) : (
              <CenteredState icon="visibility_off" title="No preview selected" light />
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

function CenteredState({
  icon,
  title,
  description,
  light,
}: {
  icon: string;
  title: string;
  description?: string;
  light?: boolean;
}) {
  return (
    <div
      className={["lt-design-view-26", (light ? "lt-design-view-24" : "lt-design-view-25")].filter(Boolean).join(" ")}
    >
      <div className="lt-design-view-27">
        <Icon name={icon} size={30} className="lt-design-view-28"  />
        <div className={["lt-design-view-31", (description ? "lt-design-view-29" : "lt-design-view-30")].filter(Boolean).join(" ")} >
          {title}
        </div>
        {description && <div className="lt-design-view-32">{description}</div>}
      </div>
    </div>
  );
}

function formatBytes(size: number) {
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${Math.round(size / 1024)} KB`;
  return `${(size / (1024 * 1024)).toFixed(1)} MB`;
}
