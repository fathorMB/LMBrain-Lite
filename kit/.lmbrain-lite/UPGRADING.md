# Upgrading the kit

Your project's `.lmbrain-lite/VERSION` says which kit it was created from. The app's About page shows both that version and the version the app bundles.

Upgrades are manual in this version of LMBrain Lite. The kit is small, so this takes a few minutes.

## Steps

1. Read `CHANGELOG.md` in the bundled kit for the versions between yours and the app's.
2. Copy the kit-owned files you did not personalize over your project's copies:
   `AGENT.md`, `OPERATOR.md`, `README.md`, `UPGRADING.md`, `CHANGELOG.md`, `templates/*`, `mcp/README.md`, `milestones/README.md`, `knowledge/README.md`, `skills/README.md`, `design/README.md`, `reports/README.md`.
3. Never overwrite: `PROJECT.md`, `milestones/M-*.md`, `LOG.md`, `NOTE.md`, `knowledge/*` pages, `skills/*` runbooks, `reports/lmbrain-kit-feedback.md`, `HARNESSES.json`.
4. Set `VERSION` to the bundled kit version.
5. Open the workspace in the app. Pulse shows a diagnostic if something is missing.

The bundled kit lives next to the installed app under `kit/.lmbrain-lite/`. On Windows: `%LOCALAPPDATA%\Programs\LMBrain Lite\kit\.lmbrain-lite\` for the per-user installer.
