import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { HarnessesView } from "../Harnesses/HarnessesView";
import { useWorkspace } from "../../hooks/useWorkspace";
import { deleteGitHubPat, getGitHubPatConfigured, getSubagentSettings, saveGitHubPat, setSubagentMaxConcurrent } from "../../lib/commands";
import { Card, Eyebrow, Pill } from "../Shared/Card";
import { UpdatesPanel } from "../Updates/UpdatesPanel";
import { CodeIndexSettingsSection } from "../CodeIndex/CodeIndexCard";

type SettingsTab = "general" | "harnesses" | "updates" | "about";
const tabs: Array<{ id: SettingsTab; label: string }> = [
  { id: "general", label: "General" },
  { id: "harnesses", label: "Harnesses" },
  { id: "updates", label: "Updates" },
  { id: "about", label: "About" },
];

export function SettingsView({ initialTab }: { initialTab?: SettingsTab }) {
  const [tab, setTab] = useState<SettingsTab>(() => initialTab ?? tabFromHash());
  useEffect(() => {
    if (initialTab)
      window.history.replaceState(null, "", `${window.location.pathname}${window.location.search}#settings/${initialTab}`);
    const sync = () => setTab(tabFromHash());
    window.addEventListener("hashchange", sync);
    return () => window.removeEventListener("hashchange", sync);
  }, [initialTab]);
  const select = (next: SettingsTab) => {
    setTab(next);
    window.history.replaceState(null, "", `${window.location.pathname}${window.location.search}#settings/${next}`);
  };
  return (
    <div style={{ height: "100%", overflow: "auto", padding: "24px 26px 40px" }}>
      <div className="lt-tabs" role="tablist" aria-label="Settings sections">
        {tabs.map((item) => (
          <button
            key={item.id}
            id={`settings-tab-${item.id}`}
            role="tab"
            aria-selected={tab === item.id}
            aria-controls={`settings-panel-${item.id}`}
            tabIndex={tab === item.id ? 0 : -1}
            onClick={() => select(item.id)}
          >
            {item.label}
          </button>
        ))}
      </div>
      <section role="tabpanel" id={`settings-panel-${tab}`} aria-labelledby={`settings-tab-${tab}`} className="lt-page">
        {tab === "general" && <GeneralPanel />}
        {tab === "harnesses" && <HarnessesView />}
        {tab === "updates" && <UpdatesPanel Switch={Switch} />}
        {tab === "about" && <AboutPanel select={select} />}
      </section>
    </div>
  );
}

function Switch({ checked, disabled, onChange, label }: { checked: boolean; disabled?: boolean; onChange: (next: boolean) => void; label: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className="lt-switch"
      disabled={disabled}
      onClick={() => onChange(!checked)}
    />
  );
}

function GeneralPanel() {
  const { showToast } = useWorkspace();
  const [enabled, setEnabled] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [patConfigured, setPatConfigured] = useState<boolean | null>(null);
  const [patDraft, setPatDraft] = useState("");
  const [motion, setMotion] = useState(() => localStorage.getItem("lmbrain-lite.motion") !== "off");
  const [maxConcurrent, setMaxConcurrent] = useState<number | null>(null);

  useEffect(() => {
    let cancelled = false;
    invoke<{ enabled: boolean }>("get_claude_eli5_preference")
      .then((preference) => {
        if (!cancelled) setEnabled(preference.enabled);
      })
      .catch((reason) => {
        if (!cancelled) setError(String(reason));
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    getGitHubPatConfigured()
      .then((value) => {
        if (!cancelled) setPatConfigured(value);
      })
      .catch(() => {
        if (!cancelled) setPatConfigured(false);
      });
    getSubagentSettings()
      .then((settings) => {
        if (!cancelled) setMaxConcurrent(settings.max_concurrent);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, []);

  const change = async (next: boolean) => {
    setError(null);
    setLoading(true);
    try {
      const preference = await invoke<{ enabled: boolean }>("set_claude_eli5_preference", { enabled: next });
      setEnabled(preference.enabled);
      showToast(preference.enabled ? "ELI5 on for new Claude sessions" : "ELI5 off");
    } catch (reason) {
      setError(String(reason));
    } finally {
      setLoading(false);
    }
  };

  const savePat = async () => {
    if (!patDraft.trim()) return;
    try {
      await saveGitHubPat(patDraft.trim());
      setPatDraft("");
      setPatConfigured(true);
      showToast("GitHub token saved to the keychain.");
    } catch (reason) {
      setError(String(reason));
    }
  };
  const removePat = async () => {
    try {
      await deleteGitHubPat();
      setPatConfigured(false);
      showToast("GitHub token removed.");
    } catch (reason) {
      setError(String(reason));
    }
  };
  const changeMaxConcurrent = async (value: number) => {
    setError(null);
    try {
      const settings = await setSubagentMaxConcurrent(value);
      setMaxConcurrent(settings.max_concurrent);
      showToast(`At most ${settings.max_concurrent} sub-agent session${settings.max_concurrent === 1 ? "" : "s"} at once.`);
    } catch (reason) {
      setError(String(reason));
    }
  };
  const toggleMotion = (next: boolean) => {
    setMotion(next);
    localStorage.setItem("lmbrain-lite.motion", next ? "on" : "off");
    window.dispatchEvent(new Event("lmbrain-lite-motion"));
  };

  return (
    <Card flat style={{ maxWidth: 820 }}>
      <Eyebrow>Claude Code</Eyebrow>
      <div className="lt-setting">
        <div>
          <div className="lt-setting-t">ELI5 output style for new Claude Code sessions</div>
          <div className="lt-setting-s">
            Stored only on this machine, off by default. Merges <code>outputStyle: ELI5</code> into{" "}
            <code>.claude/settings.local.json</code>; turning it off removes only unchanged entries managed by LMBrain Lite.
          </div>
        </div>
        <Switch checked={enabled} disabled={loading} onChange={(next) => void change(next)} label="Enable ELI5 for Claude Code" />
      </div>

      <Eyebrow style={{ marginTop: 18 }}>Sub-agents</Eyebrow>
      <div className="lt-setting">
        <div>
          <div className="lt-setting-t">Concurrent sub-agent sessions</div>
          <div className="lt-setting-s">
            The most sessions the app will have open for the lead&apos;s sub-agent requests at once. A dispatch above the cap waits for a slot; the lead is told so.
          </div>
        </div>
        <select
          className="app-select lt-input"
          aria-label="Concurrent sub-agent sessions"
          value={maxConcurrent ?? ""}
          disabled={maxConcurrent === null}
          onChange={(event) => void changeMaxConcurrent(Number(event.target.value))}
        >
          {maxConcurrent === null && <option value="">…</option>}
          {[1, 2, 3, 4, 5, 6, 7, 8].map((value) => (
            <option key={value} value={value}>
              {value}
            </option>
          ))}
        </select>
      </div>

      <Eyebrow style={{ marginTop: 18 }}>Code Index</Eyebrow>
      <CodeIndexSettingsSection Switch={Switch} />

      <Eyebrow style={{ marginTop: 18 }}>GitHub</Eyebrow>
      <div className="lt-setting">
        <div>
          <div className="lt-setting-t">Personal access token</div>
          <div className="lt-setting-s">
            Used by the Repository page to show pull requests and workflow runs. Kept in the system keychain, never in the kit.
          </div>
        </div>
        <div className="lt-field">
          {patConfigured ? (
            <>
              <span className="lt-mono lt-dim">configured</span>
              <button type="button" className="lt-btn lt-btn--ghost lt-btn--danger" onClick={() => void removePat()}>
                Remove
              </button>
            </>
          ) : (
            <>
              <input
                className="lt-input lt-input--mono"
                type="password"
                placeholder="ghp_…"
                value={patDraft}
                onChange={(e) => setPatDraft(e.target.value)}
                aria-label="GitHub personal access token"
                style={{ width: 220 }}
              />
              <button type="button" className="lt-btn" disabled={!patDraft.trim()} onClick={() => void savePat()}>
                Save
              </button>
            </>
          )}
        </div>
      </div>

      <Eyebrow style={{ marginTop: 18 }}>Appearance</Eyebrow>
      <div className="lt-setting">
        <div>
          <div className="lt-setting-t">Background motion</div>
          <div className="lt-setting-s">Slow dot grid behind the app. Off also respects the system "reduce motion" setting.</div>
        </div>
        <Switch checked={motion} onChange={toggleMotion} label="Background motion" />
      </div>
      <div className="lt-setting">
        <div>
          <div className="lt-setting-t">Light theme</div>
          <div className="lt-setting-s">Planned. The dark theme is the default for now.</div>
        </div>
        <Pill kind="neutral">later</Pill>
      </div>
      {error && (
        <p role="alert" style={{ color: "var(--crit)", marginBottom: 0, fontSize: 12.5 }}>
          {error}
        </p>
      )}
    </Card>
  );
}

function AboutPanel({ select }: { select: (tab: SettingsTab) => void }) {
  const { state } = useWorkspace();
  const workspace = state.currentWorkspace;
  const [appVersion, setAppVersion] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    getVersion()
      .then((version) => {
        if (!cancelled) setAppVersion(version);
      })
      .catch(() => {
        if (!cancelled) setAppVersion(null);
      });
    return () => {
      cancelled = true;
    };
  }, []);
  return (
    <div className="lt-stack" style={{ maxWidth: 820 }}>
      <div className="lt-grid lt-g3e">
        <Card>
          <Eyebrow>Application</Eyebrow>
          <div className="lt-mono">{appVersion ? `LMBrain Lite ${appVersion}` : "Unknown"}</div>
          <button type="button" className="lt-btn lt-btn--ghost lt-about-updates" onClick={() => select("updates")}>
            Check for updates
          </button>
        </Card>
        <Card>
          <Eyebrow>Project kit</Eyebrow>
          <div className="lt-mono">
            {workspace?.project_kit_version || workspace?.kit_version || "No workspace"}
            {workspace?.kit_migration_status === "up-to-date" ? " · up to date" : ""}
          </div>
        </Card>
        <Card>
          <Eyebrow>Bundled kit</Eyebrow>
          <div className="lt-mono">{workspace?.bundled_kit_version || "Unknown"}</div>
        </Card>
      </div>
      <Card flat>
        <Eyebrow>Kit status</Eyebrow>
        <div className="lt-mono lt-muted" style={{ fontSize: 12.5 }}>
          {workspace?.kit_migration_status ?? "unknown"}
        </div>
        <div className="lt-dim" style={{ fontSize: 12, marginTop: 6 }}>
          Kit upgrades are manual in this version: compare your <code>.lmbrain-lite/</code> with the bundled kit and copy what changed.
        </div>
      </Card>
    </div>
  );
}

function tabFromHash(): SettingsTab {
  const candidate = window.location.hash.replace(/^#settings\//, "") as SettingsTab;
  return tabs.some((tab) => tab.id === candidate) ? candidate : "general";
}
