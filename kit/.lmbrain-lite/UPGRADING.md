# Upgrading the kit

The file `.lmbrain-lite/VERSION` of your project gives the version of its kit. The About page of the app shows that version and the version of the kit in the app.

When the kit of your project is older than the kit in the app, Pulse offers an assisted upgrade. An update of the app does not migrate your projects automatically.

## Upgrade from Pulse

1. Read the `CHANGELOG.md` of the kit in the app. Read the versions between your version and the version of the app.
2. Open the project in the app and examine the **Project kit** card on Pulse. The card shows:
   - the versions;
   - the number of files to replace;
   - the files with local changes;
   - the files that the app cannot compare with a recorded baseline.
3. If the plan has no changed files and no files without a baseline, select **Migrate now**, then **Yes, migrate the kit**.
   - The app prepares the new kit before it replaces the live directory.
   - It keeps the old kit in `.lmbrain-lite-backup-<timestamp>` in the same directory.
   - After the upgrade, it updates `VERSION` and the baseline.
4. In these conditions, select **Copy migration prompt** and paste it into an agent session:
   - files have local changes;
   - files have no baseline;
   - the app cannot make the preview.

   The agent compares the files and keeps your changes. Do not think that a file without a baseline is safe to replace.

The app migration keeps the state that the project owns. If the kit of the project is newer than the kit in the app, update the app. Do not downgrade the kit. If the app cannot read a version, use the migration prompt to examine the problem before you change it.

## Manual procedure

Use these steps to upgrade the kit manually or with an agent. First, make a backup of the kit of the project.

1. Read `CHANGELOG.md` in the kit of the app. Read the versions between your version and the version of the app.
2. Copy the kit files that you did not change over the copies in your project:
   `AGENT.md`, `WRITING.md`, `OPERATOR.md`, `README.md`, `UPGRADING.md`, `CHANGELOG.md`, `templates/*`, `mcp/README.md`, `milestones/README.md`, `knowledge/README.md`, `skills/README.md`, `design/README.md`, `reports/README.md`, `memory/README.md`.

   The kit owns `memory/README.md`. The project owns each memory record in `memory/projects/`. Keep these records without changes.

3. Do not replace these files: `PROJECT.md`, `milestones/M-*.md`, `LOG.md`, `NOTE.md`, the pages in `knowledge/`, the procedures in `skills/`, `reports/lmbrain-kit-feedback.md`, `HARNESSES.json`.
4. Set `VERSION` to the version of the kit in the app.
5. Open the workspace in the app. If a file is missing, Pulse shows a diagnostic.

The kit of the app is in the installation directory of the app, in `kit/.lmbrain-lite/`. On Windows, for the installer for one user: `%LOCALAPPDATA%\Programs\LMBrain Lite\kit\.lmbrain-lite\`.
