/**
 * Closes the window. The app hosts no agent, so nothing needs a confirmation:
 * stop the file watcher, then destroy the window. A watcher that fails to stop
 * must not keep the window open, because the process ends with it.
 */
export async function closeWindow({
  stopWatcher,
  destroy,
}: {
  stopWatcher: () => Promise<unknown>;
  destroy: () => Promise<void>;
}) {
  try {
    await stopWatcher();
  } catch {
    // The watcher dies with the process.
  }
  await destroy();
}
