# Sessions

The Sessions view launches and monitors interactive agent terminals inside LMBrain.

Supported host/connection combinations:

- native Claude Code: `claude`;
- Claude through Ollama: `ollama launch claude --model <model>`;
- native Diorama: `diorama tui --workspace <cwd>` (#20).

The session contract separates the agent host from the connection route
(`native` or `ollama`). Claude Code was the only host from 0.2.0 (#19);
Diorama joins it in 0.2.1 and is native-only, because the engine and the model
it talks to are Diorama's own configuration and there is nothing for a second
route to choose. Unsupported combinations are rejected before a PTY is opened,
by `validate_route`, which is the one gate on host and route.

Preflights run before a tab exists and keep the modal open with an actionable
error:

- **Ollama**: `ollama` on `PATH`, the API answering, and the selected model
  listed with tool support.
- **Diorama**: `diorama doctor --workspace <cwd>`, bounded at 120 seconds. A
  non-zero exit is repeated back with doctor's failing and not-checked lines
  and its closing verdict, the passing lines dropped and the whole thing
  truncated at 2 KB. A *zero* exit is not on its own an answer: doctor reports
  an `.mcp.json` it could not use as a warning and still exits zero, and a
  Diorama session that cannot reach the sidecar has none of the `lite_*` tools,
  so `unusable_mcp` finds that line and the start is refused with it. Reading
  another project's report text is deliberately narrow — only a `[WARN]`/
  `[FAIL]` line whose check is `mcp`, never a `detail` line — so a format
  change there stops us noticing rather than inventing a refusal.

The Diorama executable is resolved from the machine setting `diorama_bin`
first and `PATH` second (`Settings → Harnesses`), and the resolved path is what
runs: resolving again inside the PTY would be `PATH` faith by another name. A
missing binary is reported with the path that was tried.

Every native Claude session may be pinned to a model with `--model`: the
operator picks Default, Opus, Sonnet or Haiku in **New session**. The alias
comes from the closed `ClaudeModel` set in
`src-tauri/src/models/session.rs`; no free string reaches the process. A
Diorama session has no such choice and the dialog does not show one: the model
is whatever that machine's Diorama configuration points at.

## Sub-agent dispatch (#17)

The lead asks for a sub-agent with `lite_subagent_request`; the request is a
file under `.lmbrain-lite/subagents/` that the watcher reports like any other
kit file, so it appears in the Sessions side column without a refresh. The
card shows the task, the brief, the files, the tier and the model it resolves
to (`implementation` → Sonnet, `mechanical` and `research` → Haiku; never
Opus, and the operator may switch between Sonnet and Haiku), with **Dispatch**
and **Decline**.

Dispatch opens a native session labelled `sub:<name>` on that target, with
`LMBRAIN_SUBAGENT=<request id>` in its environment so the sidecar refuses a
nested `lite_subagent_request`, and seeds the brief through `session_write` as
one bracketed paste followed by Enter, a moment after the TUI is up. Decline
takes a reason, written back into the request for the lead.

### The target, and the carrier for the one-level rule (#20)

`DispatchTarget` is what a confirmed dispatch will actually run:
`Claude { model }` or `Diorama`. The card states the host and the effective
model before the operator confirms; on Diorama the tier stays informational
and the recorded model is the literal `engine`, because the app does not know
which one the engine serves and will not invent an id. The queue records the
host beside the model, so a dispatch that waited for a slot reopens on the
target that was confirmed.

The one-level rule reaches the sidecar as `LMBRAIN_SUBAGENT` in its process
environment. Claude Code inherits it from the session environment and passes it
down; Diorama gives an MCP server only what the entry declares, merged over the
SDK's safe default set, so under that host the variable would never arrive. It
travels in the file instead: a Diorama sub-agent runs in a worktree, and that
worktree's `.mcp.json` declares `"env": { "LMBRAIN_SUBAGENT": "<SA-NN>" }` on
the sidecar entry. The main tree's file never carries it — it is the lead's
too, and a lead holding the flag could not dispatch at all — so
`register_subagent_mcp_server_in` refuses the main tree, and a Diorama dispatch
without a worktree is refused before a slot is taken or a request is queued. A
later session in that worktree clears the flag rather than inheriting a stale
one, and nothing else is ever written into that `env`.

A concurrency cap (Settings → General, default 2) counts running dispatched
sessions. A confirmed dispatch above it stays pending and marked queued, the
card says why, and the app opens it on its own when a dispatched session exits
or is closed. Killing a session, leaving the workspace, or quitting reaps
dispatched sessions like any other and closes their requests with the reason;
opening a workspace closes requests left `dispatched` by a previous run and
un-queues queued ones without opening anything.

### Sessions in git worktrees (#18)

`SessionStartRequest.worktree` names a linked worktree by the name git
registers; the path is resolved through `git worktree list`, never taken
from the client. The session's cwd is the worktree, its tab says
`wt:<name>`, and its `.mcp.json` is written in the worktree with the
sidecar's `--root` pinned to the **main** tree. Code work happens in the
worktree; every `lite_*` call lands in the main tree's `.lmbrain-lite/`, so
Pulse stays live and the checked-out copy inside the worktree is a decoy the
tools never write.

Repository creates worktrees on a branch name (`git worktree add`, in
`<repo parent>/<repo name>-worktrees/<slug>`, outside the main checkout so
nothing shows up as untracked), removes them (refused on a dirty tree or a
live session, naming which), and prunes when git reports something prunable.
Worktrees with no live session and a clean tree are marked removable; the
decision stays the operator's, and ending a session never removes one.

The dispatch card offers "in a dedicated worktree": on confirm the app creates
`agent/<task-id>-<slug>` and dispatches into it, and the request records the
worktree so the lead reads it back. A rework goes back into the same worktree;
a missing one is an error, not a fresh worktree.

### Rework goes back to the sub-agent that did the work (#22)

Every native Claude session is launched under an id the app assigns
(`claude --session-id <uuid>`, the same UUID as the LMBrain session), so the
host's own session can be found again after the LMBrain one is gone. The
request file records both ids. A dispatched sub-agent that logs a `report`
line is marked *awaiting review* and its session stays open until the
operator closes it or the request is closed; it is never killed the moment it
delivers.

The lead requests rework with `rework_of`; the card shows the route before the
operator confirms, and the request file and `lite_subagent_list` record the
route taken:

1. **Live.** The original session is still running: the feedback is written
   into it through `session_write`, the session now serves the rework request,
   and the original is closed as superseded. Full context, no new session, no
   slot needed.
2. **Resumed.** The session has exited but the app assigned a host session id:
   a new session runs `claude --resume <id>` in the same directory, on the
   model the tier resolves to, and receives only the feedback. Claude Code
   stores its sessions itself, so this works across an app restart.
3. **Fresh.** Neither is possible (no host id recorded, or a host that cannot
   resume): a new session is seeded with the original brief, the feedback and
   what the previous attempt logged, and the card, the file
   (`context_reused: false`) and `lite_subagent_list` say that context was not
   reused, so the lead restates what matters instead of assuming the agent
   remembers.

`--session-id` and `--resume` never travel together; the Ollama route launches
through `ollama launch` and assigns nothing, so it has no route 2. Diorama
takes the same pair under its own names, `--session-id` and `--resume-id`, so
it has one.

## Backend

Sessions are owned by `SessionManager` in `src-tauri/src/commands/sessions.rs`.

The backend:

- starts each process in a PTY with `portable-pty`;
- uses the active workspace root as `cwd`;
- streams PTY output to the frontend as `session-output`;
- accepts terminal input through `session_write`;
- propagates terminal size through `session_resize`;
- buffers output before frontend attach so initial TUI frames are not lost;
- reports exits through `session-exit`;
- kills sessions when requested or when the app exits.

Native Claude sessions load the workspace `.mcp.json` just like an external
Claude Code launch. LMBrain refreshes that file when the workspace is opened and
again immediately before starting a native Claude session. It prefers a
resolvable absolute bundled `lmbrain-lite-mcp` sidecar path when it can discover one,
and appends that binary's directory plus `LMBRAIN_MCP_BIN` to the child environment, so
app-launched Claude sessions are not dependent on the user's interactive shell
`PATH`.

## Frontend

`src/components/Sessions/SessionsView.tsx` renders a tab-based session workspace. A tab strip shows all active sessions; clicking a tab switches the active terminal. Each tab displays the session label, mode/exit status, and a close button.

Terminals are rendered by `SessionTerminal`, using `@xterm/xterm` and
`@xterm/addon-fit`. Every open tab keeps its xterm instance mounted; inactive
panes are hidden and the selected pane is refit/focused when activated. This
preserves in-memory scrollback, selection, and output accumulated while another
tab or app view is active. History is still process-memory state and does not
survive closing the tab or restarting LMBrain.

Wheel handling is buffer-aware. Normal terminal output follows xterm's native
wheel path. When a full-screen application activates the alternate buffer,
LMBrain delegates mouse tracking to xterm. Modifier-assisted wheel gestures are
left to xterm/the host.

LMBrain uses xterm 6 for corrected alternate-buffer wheel and viewport handling.

Each terminal shows Copy and Paste controls plus shortcut guidance:

- select text and press `Ctrl+C`, or use `Ctrl+Shift+C` / macOS `Cmd+C`, to copy;
- bare `Ctrl+C` with no selection remains the terminal interrupt signal;
- use `Ctrl+Shift+V` / macOS `Cmd+V` to paste;
- paste goes through xterm's paste path so applications receive bracketed-paste
  sequences when they enable that terminal mode.

Clipboard success, empty-selection/clipboard, and permission failures are shown
in the terminal toolbar. Clipboard access remains user initiated; LMBrain does
not read or write the clipboard in the background.

Session state lives in `WorkspaceContext` as `SessionInfo[]` with an `activeSessionId`. The Sessions view remains mounted while the app is open so terminals survive navigation between views.

## Ollama Models

Ollama model discovery runs in Rust, not in the webview. The backend first queries the local Ollama API at `http://localhost:11434/api/tags`, then falls back to parsing `ollama list` output. Models are filtered to those with tool capability where available.

Session start is stricter than display discovery: every Ollama-routed launch
must revalidate the selected model against the live API before PTY allocation.
This prevents stale, arbitrary, or non-tool-capable model identifiers from
reaching an agent command.

## Terminal scroll and selection policy

Scroll gestures are resolved at event time from the active xterm buffer and
the mouse-tracking mode the TUI actually enabled, never from a per-host
assumption:

- Normal buffer: native xterm wheel scrolling for every host.
- Alternate buffer with mouse tracking enabled: wheel events delegate to
  xterm's native mouse reports so the TUI scrolls itself.
- Alternate buffer without tracking: Claude Code and unknown hosts degrade
  visibly with a hint instead of swallowing the gesture.

The terminal toolbar intentionally does not duplicate native copy, paste, or
scroll actions. Drag to select in normal buffers; use Shift+drag while a TUI
captures the mouse. Standard terminal shortcuts handle clipboard interaction.
Durable transcript search remains available from the session's **Search logs**
panel.

### Manual harness verification checklist

Run before release on Windows for each supported harness (Claude Code, Diorama):

- [ ] Mouse wheel up/down scrolls (or visibly explains why not).
- [ ] Shift+drag selects while the TUI tracks the mouse.
- [ ] Copy and paste work through the documented keyboard shortcuts.
- [ ] Ctrl+C without a selection interrupts the harness (SIGINT).
- [ ] Clipboard failures show a specific, actionable message.

## Scope

Sessions are ephemeral. They live while the app is open and are not restored after restart.
