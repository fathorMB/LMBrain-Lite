import { useId, useRef, useState, type KeyboardEvent, type ReactNode } from "react";

export interface DrawerTab {
  id: string;
  label: string;
  content: ReactNode;
}

export interface DetailDrawerProps {
  /** A closed drawer renders nothing. */
  open?: boolean;
  title: ReactNode;
  subtitle?: ReactNode;
  /** The name of the panel for assistive technology. */
  ariaLabel: string;
  /** With `onClose` the drawer has a close button and closes on Escape. */
  onClose?: () => void;
  /** The tabs of the panel. Without tabs, the drawer shows `children`. */
  tabs?: DrawerTab[];
  /** The selected tab, when the page controls it. */
  activeTab?: string;
  onTabChange?: (id: string) => void;
  children?: ReactNode;
  footer?: ReactNode;
  /** Float on the right edge of the window, not in the layout of the page. */
  overlay?: boolean;
  className?: string;
}

/**
 * The right-side panel for "click an item → see it". It is not a modal: the
 * page stays usable. It enters with a short slide; the duration is `--dur-2`.
 */
export function DetailDrawer({
  open = true,
  title,
  subtitle,
  ariaLabel,
  onClose,
  tabs,
  activeTab,
  onTabChange,
  children,
  footer,
  overlay = false,
  className,
}: DetailDrawerProps) {
  const base = useId();
  const [ownTab, setOwnTab] = useState<string | undefined>(undefined);
  const tabRefs = useRef(new Map<string, HTMLButtonElement>());

  if (!open) return null;

  const wanted = activeTab ?? ownTab;
  const current = tabs?.find((tab) => tab.id === wanted) ?? tabs?.[0];
  const select = (id: string) => {
    setOwnTab(id);
    onTabChange?.(id);
  };

  const onTabKey = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (!tabs) return;
    let next: number;
    if (event.key === "ArrowRight") next = (index + 1) % tabs.length;
    else if (event.key === "ArrowLeft") next = (index - 1 + tabs.length) % tabs.length;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = tabs.length - 1;
    else return;
    const target = tabs[next];
    if (!target) return;
    event.preventDefault();
    select(target.id);
    tabRefs.current.get(target.id)?.focus();
  };

  return (
    // The panel closes on Escape from any control inside it.
    // eslint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <aside
      className={["lt-drawer", overlay ? "lt-drawer--overlay" : "", className].filter(Boolean).join(" ")}
      aria-label={ariaLabel}
      onKeyDown={(event) => {
        if (event.key === "Escape" && onClose) {
          event.stopPropagation();
          onClose();
        }
      }}
    >
      <header className="lt-drawer-head">
        <div className="lt-drawer-titles">
          <div className="lt-drawer-title">{title}</div>
          {subtitle !== undefined && <div className="lt-drawer-sub">{subtitle}</div>}
        </div>
        {onClose && (
          <button type="button" className="lt-btn lt-btn--ghost lt-btn--icon" aria-label={`Close: ${ariaLabel}`} onClick={onClose}>
            <span aria-hidden="true">✕</span>
          </button>
        )}
      </header>
      {tabs && tabs.length > 0 && (
        <div className="lt-drawer-tabs" role="tablist" aria-label={ariaLabel}>
          {tabs.map((tab, index) => {
            const on = tab.id === current?.id;
            return (
              <button
                key={tab.id}
                ref={(node) => {
                  if (node) tabRefs.current.set(tab.id, node);
                  else tabRefs.current.delete(tab.id);
                }}
                type="button"
                role="tab"
                id={`${base}-tab-${tab.id}`}
                aria-selected={on}
                aria-controls={`${base}-panel-${tab.id}`}
                tabIndex={on ? 0 : -1}
                onClick={() => select(tab.id)}
                onKeyDown={(event) => onTabKey(event, index)}
              >
                {tab.label}
              </button>
            );
          })}
        </div>
      )}
      {current ? (
        <div
          key={current.id}
          className="lt-drawer-pane"
          role="tabpanel"
          id={`${base}-panel-${current.id}`}
          aria-labelledby={`${base}-tab-${current.id}`}
        >
          {current.content}
        </div>
      ) : (
        <div className="lt-drawer-pane">{children}</div>
      )}
      {footer !== undefined && <footer className="lt-drawer-foot">{footer}</footer>}
    </aside>
  );
}
