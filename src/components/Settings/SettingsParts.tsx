import { type ReactNode } from "react";
import { Icon } from "../Shared/Icon";
import { useGpuReduced, useMotion } from "../Viz";

export function Switch({ checked, disabled, onChange, label }: { checked: boolean; disabled?: boolean; onChange: (next: boolean) => void; label: string }) {
  return <button type="button" role="switch" aria-checked={checked} aria-label={label} className="lt-switch" disabled={disabled} onClick={() => onChange(!checked)} />;
}

/** A card of settings with an icon, a title and a one-line purpose. */
export function SettingsSection({ icon, title, purpose, children, id }: { icon: string; title: string; purpose: ReactNode; children: ReactNode; id?: string }) {
  const heading = `settings-section-${id ?? title.toLowerCase().replace(/\W+/g, "-")}`;
  return (
    <section className="lt-set-card" aria-labelledby={heading}>
      <header className="lt-set-card-head">
        <span className="lt-set-card-icon" aria-hidden="true">
          <Icon name={icon} size={16} />
        </span>
        <div>
          <h2 id={heading}>{title}</h2>
          <p>{purpose}</p>
        </div>
      </header>
      <div className="lt-set-card-body">{children}</div>
    </section>
  );
}

export function Saved({ show }: { show: boolean }) {
  return (
    <span className={`lt-set-saved${show ? " is-on" : ""}`} role="status" aria-live="polite">
      {show && (
        <>
          <Icon name="check" size={12} /> Saved
        </>
      )}
    </span>
  );
}

export function SettingRow({ title, hint, control, saved = false }: { title: ReactNode; hint?: ReactNode; control: ReactNode; saved?: boolean }) {
  return (
    <div className="lt-set-row">
      <div className="lt-set-row-text">
        <div className="lt-set-row-title">{title}</div>
        {hint && <div className="lt-set-row-hint">{hint}</div>}
      </div>
      <div className="lt-set-row-control">
        <Saved show={saved} />
        {control}
      </div>
    </div>
  );
}

/** A small live preview of the motion: it moves only when the motion is on. */
export function MotionPreview() {
  const motion = useMotion();
  const lowGpu = useGpuReduced();
  const reduced = typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const text = motion.enabled ? "Moving: charts draw in, live links pulse." : lowGpu ? "Still: Reduce GPU use is on." : reduced ? "Still: the system asks for reduced motion." : "Still: every animation is off.";
  return (
    <div className={`lt-set-preview${motion.enabled ? " is-on" : ""}`} role="img" aria-label={`Motion preview. ${text}`}>
      <div className="lt-set-preview-stage" aria-hidden="true">
        <span className="lt-set-preview-grid" />
        <span className="lt-set-preview-bar" style={{ height: "40%" }} />
        <span className="lt-set-preview-bar" style={{ height: "70%" }} />
        <span className="lt-set-preview-bar" style={{ height: "55%" }} />
        <span className="lt-set-preview-dot" />
      </div>
      <span className="lt-set-preview-text">{text}</span>
    </div>
  );
}
