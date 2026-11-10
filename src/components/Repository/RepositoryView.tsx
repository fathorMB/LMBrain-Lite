import "./RepositoryView.css";
import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import * as commands from "../../lib/commands";
import type { GitDetails, GitFile, GitHubDashboard, GitHubWorkflowRun, GitWorktree, LogEntry } from "../../types";
import { useWorkspace } from "../../hooks/useWorkspace";
import { RefreshButton } from "../RefreshButton";
import { setRoadmapTarget } from "../Roadmap/target";
import { Icon } from "../Shared/Icon";
import { ChipFilter, EmptyState, Skeleton } from "../Viz";
import { GitDiffModal } from "./GitDiffModal";
import { PullCard, RunLane, TokenCard } from "./GitHubParts";
import { BranchHeader, ChangeMap, CommitTimeline, WorktreeCards } from "./RepositoryParts";
import { WorkflowRunModal } from "./WorkflowRunModal";
import { githubErrorText, milestoneTags } from "./model";

interface LocalData {
  details: GitDetails;
  worktrees: GitWorktree[];
}

interface RemoteData {
  dashboard: GitHubDashboard | null;
  hasToken: boolean;
  error: string | null;
}

/** The log lines that the commit timeline reads for the milestone tags. */
const LOG_DEPTH = 500;
/** The watcher sends many events for one save: the page reads git once after a pause. */
const RELOAD_DELAY_MS = 600;

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string" && value.trim()) return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}

async function fetchLocal(): Promise<LocalData> {
  const details = await commands.getGitDetails();
  const worktrees = await commands.getGitWorktrees().catch(() => [] as GitWorktree[]);
  return { details, worktrees };
}

async function fetchRemote(details: GitDetails): Promise<RemoteData> {
  const hasToken = await commands.getGitHubPatConfigured().catch(() => false);
  if (!details.owner || !details.repo) return { dashboard: null, hasToken, error: null };
  try {
    return { dashboard: await commands.getGitHubDashboard(details.owner, details.repo), hasToken, error: null };
  } catch (reason) {
    return { dashboard: null, hasToken, error: errorMessage(reason, "GitHub did not answer.") };
  }
}

type Loaded = { local: LocalData; remote: RemoteData; log: LogEntry[] } | { error: string };

async function fetchEverything(): Promise<Loaded> {
  let local: LocalData;
  try {
    local = await fetchLocal();
  } catch (reason) {
    return { error: errorMessage(reason, "Failed to load Git details") };
  }
  const [remote, log] = await Promise.all([fetchRemote(local.details), commands.getProjectLog(LOG_DEPTH).catch(() => [] as LogEntry[])]);
  return { local, remote, log: log ?? [] };
}

/** Repository (#48): the branch, a map of the changes, the recent commits, the worktrees and GitHub. */
export function RepositoryView() {
  const { navigateTo } = useWorkspace();
  const [local, setLocal] = useState<LocalData | null>(null);
  const [remote, setRemote] = useState<RemoteData | null>(null);
  const [log, setLog] = useState<LogEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [scope, setScope] = useState("");
  const [selectedFile, setSelectedFile] = useState<GitFile | null>(null);
  const [selectedRun, setSelectedRun] = useState<GitHubWorkflowRun | null>(null);
  const [busy, setBusy] = useState(false);
  const [worktreeError, setWorktreeError] = useState<string | null>(null);
  const alive = useRef(true);

  const reloadLocal = useCallback(async () => {
    try {
      const data = await fetchLocal();
      if (alive.current) {
        setLocal(data);
        setError(null);
      }
      return data;
    } catch (reason) {
      if (alive.current) setError(errorMessage(reason, "Failed to load Git details"));
      return null;
    }
  }, []);

  const apply = useCallback((result: Loaded) => {
    if (!alive.current) return;
    if ("error" in result) {
      setError(result.error);
    } else {
      setLocal(result.local);
      setRemote(result.remote);
      setLog(result.log);
      setError(null);
    }
    setLoading(false);
  }, []);

  const loadAll = () => {
    setLoading(true);
    void fetchEverything().then(apply);
  };

  useEffect(() => {
    alive.current = true;
    void fetchEverything().then(apply);
    return () => {
      alive.current = false;
    };
  }, [apply]);

  // The watcher reports a change: read the local state again, after a pause.
  useEffect(() => {
    let timer: number | undefined;
    const subscription = listen("file-changed", () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void reloadLocal(), RELOAD_DELAY_MS);
    }).catch(() => () => {});
    return () => {
      window.clearTimeout(timer);
      void subscription.then((unlisten) => unlisten());
    };
  }, [reloadLocal]);

  const actOnWorktrees = async (action: () => Promise<unknown>) => {
    setBusy(true);
    setWorktreeError(null);
    try {
      await action();
      await reloadLocal();
    } catch (reason) {
      setWorktreeError(errorMessage(reason, "The worktree operation failed."));
    } finally {
      setBusy(false);
    }
  };

  const details = local?.details ?? null;
  const worktrees = local?.worktrees ?? [];
  const scoped = worktrees.find((worktree) => worktree.name === scope && !worktree.prunable) ?? null;
  const effectiveScope = scoped ? scope : "";
  const files = scoped ? (scoped.details?.files ?? []) : (details?.files ?? []);
  const scopeOptions = [{ value: "", label: "Main tree", count: details?.files.length ?? 0 }, ...worktrees.filter((worktree) => !worktree.prunable && worktree.details).map((worktree) => ({ value: worktree.name, label: worktree.branch ?? worktree.name, count: worktree.details?.files.length ?? 0 }))];
  const milestones = milestoneTags(details?.recent_commits ?? [], log);
  const github = Boolean(details?.owner && details?.repo);

  return (
    <div className="lt-repo">
      <div className="lt-repo-main">
        <header className="lt-repo-actions">
          <RefreshButton loading={loading} onClick={loadAll} />
        </header>

        {error && (
          <div className="lt-critbox" role="alert">
            <b>Error loading repository data.</b> {error}
          </div>
        )}

        {details ? <BranchHeader details={details} worktrees={worktrees.length} /> : !error && <Skeleton variant="block" height={140} label="Loading the repository" />}

        {details && (
          <div className="lt-repo-grid">
            <section className="lt-repo-section" aria-labelledby="lt-repo-changes">
              <header className="lt-repo-section-head">
                <h2 id="lt-repo-changes">Changes</h2>
                {scopeOptions.length > 1 && <ChipFilter label="Tree" hideLabel value={effectiveScope} onChange={setScope} options={scopeOptions} />}
              </header>
              <ChangeMap files={files} scopeLabel={scoped ? (scoped.branch ?? scoped.name) : "the main tree"} onOpen={setSelectedFile} />
            </section>

            <section className="lt-repo-section" aria-labelledby="lt-repo-history">
              <header className="lt-repo-section-head">
                <h2 id="lt-repo-history">Recent commits</h2>
                <span className="lt-dim">Milestone tags come from the commit lines of the kit log.</span>
              </header>
              <CommitTimeline
                commits={details.recent_commits}
                milestones={milestones}
                onMilestone={(id) => {
                  setRoadmapTarget(id);
                  navigateTo("roadmap");
                }}
              />
            </section>

            <section className="lt-repo-section lt-repo-section--wide" aria-labelledby="lt-repo-worktrees">
              <header className="lt-repo-section-head">
                <h2 id="lt-repo-worktrees">Worktrees · {worktrees.length}</h2>
              </header>
              <WorktreeCards
                worktrees={worktrees}
                busy={busy}
                error={worktreeError}
                scope={effectiveScope}
                onCreate={(branch) => actOnWorktrees(() => commands.createGitWorktree(branch))}
                onRemove={(name) => void actOnWorktrees(() => commands.removeGitWorktree(name))}
                onPrune={() => void actOnWorktrees(commands.pruneGitWorktrees)}
                onScope={setScope}
              />
            </section>
          </div>
        )}

        {details && (
          <section className="lt-repo-section" aria-labelledby="lt-repo-github">
            <header className="lt-repo-section-head">
              <h2 id="lt-repo-github">GitHub</h2>
              {github && (
                <span className="lt-dim lt-mono">
                  {details.owner}/{details.repo}
                </span>
              )}
            </header>
            {!github ? (
              <EmptyState compact illustration={<Icon name="link_off" size={22} />} title="No GitHub remote" hint="The origin remote of this repository is not on GitHub. Pull requests and Actions runs show here for a GitHub remote." />
            ) : (
              <>
                {remote && <TokenCard hasToken={remote.hasToken} onChanged={loadAll} />}
                {remote?.error && (
                  <div className="lt-critbox" role="alert">
                    {githubErrorText(remote.error, remote.hasToken, `${details.owner}/${details.repo}`)}
                  </div>
                )}
                <div className="lt-repo-lanes">
                  <div className="lt-repo-lane" aria-labelledby="lt-repo-prs">
                    <h3 id="lt-repo-prs">
                      Open pull requests <span>{remote?.dashboard?.pull_requests.length ?? 0}</span>
                    </h3>
                    {!remote ? (
                      <Skeleton lines={3} label="Loading the pull requests" />
                    ) : !remote.dashboard ? (
                      <EmptyState compact title="No pull request data" hint={remote.error ? "The message above says why." : "GitHub did not give the data."} />
                    ) : remote.dashboard.pull_requests.length === 0 ? (
                      <EmptyState compact title="No open pull requests" />
                    ) : (
                      <div className="lt-repo-prs lt-stagger">
                        {remote.dashboard.pull_requests.map((pr) => (
                          <PullCard key={pr.number} pr={pr} />
                        ))}
                      </div>
                    )}
                  </div>
                  <div className="lt-repo-lane" aria-labelledby="lt-repo-runs">
                    <h3 id="lt-repo-runs">
                      Actions runs <span>{remote?.dashboard?.workflow_runs.length ?? 0}</span>
                    </h3>
                    {!remote ? (
                      <Skeleton lines={3} label="Loading the runs" />
                    ) : !remote.dashboard ? (
                      <EmptyState compact title="No workflow run data" hint={remote.error ? "The message above says why." : "GitHub did not give the data."} />
                    ) : (
                      <RunLane runs={remote.dashboard.workflow_runs} onOpen={setSelectedRun} />
                    )}
                  </div>
                </div>
              </>
            )}
          </section>
        )}
      </div>

      {selectedFile && <GitDiffModal key={`${effectiveScope}:${selectedFile.diff_target}:${selectedFile.path}`} file={selectedFile} worktree={effectiveScope || undefined} onClose={() => setSelectedFile(null)} />}
      {selectedRun && <WorkflowRunModal key={selectedRun.id} run={selectedRun} onClose={() => setSelectedRun(null)} />}
    </div>
  );
}
