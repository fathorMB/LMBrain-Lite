import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";
import { deleteGitHubPat, getCodeIndexSettings, getGitHubPatConfigured, getGraphicsSettings, restartApp, saveGitHubPat, setCodeIndexEnabled, setReduceGpu } from "../../lib/commands";
import type { CodeIndexSettings, GraphicsSettings } from "../../types";
import { TokensavePath } from "../CodeIndex/CodeIndexCard";
import { MOTION_EVENT, MOTION_STORAGE_KEY, setGpuReduced, useGpuReduced } from "../Viz";
import { MotionPreview, Saved, SettingRow, SettingsSection, Switch } from "./SettingsParts";
import { useSaved } from "./useSaved";

function message(reason: unknown): string {
  return reason instanceof Error ? reason.message : String(reason);
}

function readMotion(): boolean {
  try {
    return localStorage.getItem(MOTION_STORAGE_KEY) !== "off";
  } catch {
    return true;
  }
}

/** Settings → General: one card for each area, each change confirmed with a check mark. */
export function GeneralPanel() {
  return (
    <div className="lt-set-cards lt-stagger">
      <ClaudeSection />
      <CodeIndexSection />
      <GitHubSection />
      <AppearanceSection />
    </div>
  );
}

function ClaudeSection() {
  const [enabled, setEnabled] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [saved, flash] = useSaved();

  useEffect(() => {
    let alive = true;
    invoke<{ enabled: boolean }>("get_claude_eli5_preference")
      .then((preference) => {
        if (alive) setEnabled(preference.enabled);
      })
      .catch((reason: unknown) => {
        if (alive) setError(message(reason));
      })
      .finally(() => {
        if (alive) setLoading(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  const change = async (next: boolean) => {
    setError(null);
    setLoading(true);
    try {
      const preference = await invoke<{ enabled: boolean }>("set_claude_eli5_preference", { enabled: next });
      setEnabled(preference.enabled);
      flash();
    } catch (reason) {
      setError(message(reason));
    } finally {
      setLoading(false);
    }
  };

  return (
    <SettingsSection icon="mcp" title="Claude Code" purpose="How the Claude Code sessions in this workspace talk to you.">
      <SettingRow
        title="ELI5 output style for new sessions"
        hint={
          <>
            Stored only on this machine, off by default. It merges <code>outputStyle: ELI5</code> into <code>.claude/settings.local.json</code>. Off removes only the unchanged entries that LMBrain Lite manages.
          </>
        }
        saved={saved}
        control={<Switch checked={enabled} disabled={loading} onChange={(next) => void change(next)} label="Enable ELI5 for Claude Code" />}
      />
      {error && (
        <p role="alert" className="lt-set-error">
          {error}
        </p>
      )}
    </SettingsSection>
  );
}

function CodeIndexSection() {
  const [settings, setSettings] = useState<CodeIndexSettings | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saved, flash] = useSaved();
  const [pathSaved, flashPath] = useSaved();

  useEffect(() => {
    let alive = true;
    getCodeIndexSettings()
      .then((value) => {
        if (alive) setSettings(value);
      })
      .catch((reason: unknown) => {
        if (alive) setError(message(reason));
      });
    return () => {
      alive = false;
    };
  }, []);

  const toggle = async (next: boolean) => {
    setError(null);
    try {
      setSettings(await setCodeIndexEnabled("global", next));
      flash();
    } catch (reason) {
      setError(message(reason));
    }
  };

  return (
    <SettingsSection icon="code_analysis" title="Code Index" purpose="The local tokensave index that the agents use to navigate the code.">
      <SettingRow
        title="Code Index for every workspace"
        hint={
          <>
            On by default. The app indexes each workspace with the tokensave on this machine and registers the <code>tokensave</code> server for the agents. Off removes only the entry that LMBrain Lite wrote. The index stays.
          </>
        }
        saved={saved}
        control={<Switch checked={settings?.enabled ?? true} disabled={settings === null} onChange={(next) => void toggle(next)} label="Code index for every workspace" />}
      />
      <div className="lt-set-row lt-set-row--stack">
        <TokensavePath
          onSaved={(value) => {
            setSettings(value);
            flashPath();
          }}
        />
        <Saved show={pathSaved} />
      </div>
      {error && (
        <p role="alert" className="lt-set-error">
          {error}
        </p>
      )}
    </SettingsSection>
  );
}

function GitHubSection() {
  const [configured, setConfigured] = useState<boolean | null>(null);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [saved, flash] = useSaved();

  useEffect(() => {
    let alive = true;
    getGitHubPatConfigured()
      .then((value) => {
        if (alive) setConfigured(value);
      })
      .catch(() => {
        if (alive) setConfigured(false);
      });
    return () => {
      alive = false;
    };
  }, []);

  const save = async () => {
    if (!draft.trim()) return;
    setError(null);
    try {
      await saveGitHubPat(draft.trim());
      setDraft("");
      setConfigured(true);
      flash();
    } catch (reason) {
      setError(message(reason));
    }
  };

  const remove = async () => {
    setError(null);
    try {
      await deleteGitHubPat();
      setConfigured(false);
      flash();
    } catch (reason) {
      setError(message(reason));
    }
  };

  return (
    <SettingsSection icon="key" title="GitHub" purpose="The token that the Repository page uses for pull requests, reviews, checks and runs.">
      <SettingRow
        title="Personal access token"
        hint="Kept in the credential store of the system, never in the kit. Read access to pull requests, actions and checks is enough."
        saved={saved}
        control={
          configured ? (
            <span className="lt-set-inline">
              <span className="lt-set-state lt-set-state--good">configured</span>
              <button type="button" className="lt-btn lt-btn--ghost lt-btn--danger" onClick={() => void remove()}>
                Remove
              </button>
            </span>
          ) : (
            <span className="lt-set-inline">
              <input className="lt-input lt-input--mono lt-set-token" type="password" placeholder="github_pat_…" value={draft} onChange={(event) => setDraft(event.target.value)} aria-label="GitHub personal access token" disabled={configured === null} />
              <button type="button" className="lt-btn" disabled={!draft.trim()} onClick={() => void save()}>
                Save
              </button>
            </span>
          )
        }
      />
      {error && (
        <p role="alert" className="lt-set-error">
          {error}
        </p>
      )}
    </SettingsSection>
  );
}

function AppearanceSection() {
  const [motion, setMotion] = useState(readMotion);
  const lowGpu = useGpuReduced();
  const [saved, flash] = useSaved();

  const toggle = (next: boolean) => {
    setMotion(next);
    try {
      localStorage.setItem(MOTION_STORAGE_KEY, next ? "on" : "off");
    } catch {
      // The setting then lasts for this window only.
    }
    window.dispatchEvent(new Event(MOTION_EVENT));
    flash();
  };

  return (
    <SettingsSection icon="pulse" title="Appearance" purpose="How the app looks and moves.">
      <SettingRow
        title="Background motion"
        hint={
          lowGpu
            ? "No effect while Reduce GPU use is on: every animation is off. This value applies again when you turn it off."
            : "The master switch of every animation: the dot grid, the charts that draw in, the live links and the counters. The system setting for reduced motion also stops them."
        }
        saved={saved}
        control={<Switch checked={motion} disabled={lowGpu} onChange={toggle} label="Background motion" />}
      />
      <MotionPreview />
      <GpuRow />
      <SettingRow title="Light theme" hint="Planned. The dark theme is the default for now." control={<span className="lt-set-state">later</span>} />
    </SettingsSection>
  );
}

/** Reduce GPU use (#89): the page changes immediately, the web view after a restart. */
function GpuRow() {
  const reduced = useGpuReduced();
  const [settings, setSettings] = useState<GraphicsSettings | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saved, flash] = useSaved();

  useEffect(() => {
    let alive = true;
    getGraphicsSettings()
      .then((value) => {
        if (alive) setSettings(value);
      })
      .catch((reason: unknown) => {
        if (alive) setError(message(reason));
      });
    return () => {
      alive = false;
    };
  }, []);

  const toggle = async (next: boolean) => {
    setError(null);
    setBusy(true);
    try {
      const value = await setReduceGpu(next);
      setSettings(value);
      setGpuReduced(value.reduce_gpu);
      flash();
    } catch (reason) {
      setError(message(reason));
    } finally {
      setBusy(false);
    }
  };

  const restart = async () => {
    setError(null);
    try {
      await restartApp();
    } catch (reason) {
      setError(message(reason));
    }
  };

  return (
    <>
      <SettingRow
        title="Reduce GPU use"
        hint={
          <>
            For a machine where a game engine or a local model needs the GPU. Stored only on this machine, off by default. It removes the dot grid, the blur and every animation.
            {settings?.web_view_supported && " After a restart, the app also draws without the GPU. Then the processor does this work, and scrolling can be less smooth."}
          </>
        }
        saved={saved}
        control={<Switch checked={settings?.reduce_gpu ?? reduced} disabled={settings === null || busy} onChange={(next) => void toggle(next)} label="Reduce GPU use" />}
      />
      {settings?.restart_required && (
        <SettingRow
          title="Restart to complete the change"
          hint={settings.reduce_gpu ? "The page already uses less GPU. The app still draws with the GPU until it restarts." : "The app still draws without the GPU until it restarts."}
          control={
            <button type="button" className="lt-btn" disabled={busy} onClick={() => void restart()}>
              Restart now
            </button>
          }
        />
      )}
      {error && (
        <p role="alert" className="lt-set-error">
          {error}
        </p>
      )}
    </>
  );
}
