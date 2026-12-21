import "./SettingsView.css";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { HarnessesView } from "../Harnesses/HarnessesView";
import { Icon } from "../Shared/Icon";
import { UpdatesPanel } from "../Updates/UpdatesPanel";
import { AboutPanel } from "./SettingsAbout";
import { GeneralPanel } from "./SettingsGeneral";
import { PeeringPanel } from "./SettingsPeering";
import { Switch } from "./SettingsParts";

type SettingsTab = "general" | "peering" | "harnesses" | "updates" | "about";
const tabs: Array<{ id: SettingsTab; label: string; icon: string }> = [
  { id: "general", label: "General", icon: "settings" },
  { id: "peering", label: "Peering", icon: "link" },
  { id: "harnesses", label: "Harnesses", icon: "environment" },
  { id: "updates", label: "Updates", icon: "download" },
  { id: "about", label: "About", icon: "help" },
];

/** Settings (#51): section cards, the hosts as tiles, the updates as a version line, and About with the kit history. */
export function SettingsView({ initialTab }: { initialTab?: SettingsTab }) {
  const [tab, setTab] = useState<SettingsTab>(() => initialTab ?? tabFromHash());
  const tabRefs = useRef(new Map<SettingsTab, HTMLButtonElement>());

  useEffect(() => {
    if (initialTab) window.history.replaceState(null, "", `${window.location.pathname}${window.location.search}#settings/${initialTab}`);
    const sync = () => setTab(tabFromHash());
    window.addEventListener("hashchange", sync);
    return () => window.removeEventListener("hashchange", sync);
  }, [initialTab]);

  const select = (next: SettingsTab) => {
    setTab(next);
    window.history.replaceState(null, "", `${window.location.pathname}${window.location.search}#settings/${next}`);
  };

  const onKey = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = tabs[(index + step + tabs.length) % tabs.length]!.id;
    select(next);
    tabRefs.current.get(next)?.focus();
  };

  return (
    <div className="lt-settings">
      <div className="lt-settings-main">
        <div className="lt-settings-tabs" role="tablist" aria-label="Settings sections">
          {tabs.map((item, index) => (
            <button
              key={item.id}
              ref={(node) => {
                if (node) tabRefs.current.set(item.id, node);
                else tabRefs.current.delete(item.id);
              }}
              id={`settings-tab-${item.id}`}
              role="tab"
              aria-selected={tab === item.id}
              aria-controls={`settings-panel-${item.id}`}
              tabIndex={tab === item.id ? 0 : -1}
              onClick={() => select(item.id)}
              onKeyDown={(event) => onKey(event, index)}
            >
              <Icon name={item.icon} size={14} />
              {item.label}
            </button>
          ))}
        </div>
        <section role="tabpanel" id={`settings-panel-${tab}`} aria-labelledby={`settings-tab-${tab}`} className="lt-settings-panel">
          {tab === "general" && <GeneralPanel />}
          {tab === "peering" && <PeeringPanel />}
          {tab === "harnesses" && <HarnessesView />}
          {tab === "updates" && <UpdatesPanel Switch={Switch} />}
          {tab === "about" && <AboutPanel onUpdates={() => select("updates")} />}
        </section>
      </div>
    </div>
  );
}

function tabFromHash(): SettingsTab {
  const candidate = window.location.hash.replace(/^#settings\//, "") as SettingsTab;
  return tabs.some((tab) => tab.id === candidate) ? candidate : "general";
}
