# Release

LMBrain Lite uses one shared version for the desktop app, the `lmbrain-lite-mcp` sidecar, and the bundled kit.

## Version alignment

These must all carry the same version:

- `package.json` (`version`; `src-tauri/tauri.conf.json` reads it from here)
- `src-tauri/Cargo.toml`
- `lmbrain-core/Cargo.toml`
- `lmbrain-mcp/Cargo.toml`
- `kit/.lmbrain-lite/VERSION`

Check with:

```bash
node scripts/check-version.mjs
```

## Cutting a release

1. Bump the version in the five files above. Run `cargo update --workspace --offline` so `Cargo.lock` follows.
2. Add the entry to `CHANGELOG.md`; add kit changes to `kit/.lmbrain-lite/CHANGELOG.md` and, if a project must do something to upgrade, to `kit/.lmbrain-lite/UPGRADING.md`.
3. Run the local gate: `node scripts/check-version.mjs`, `corepack pnpm lint`, `corepack pnpm test`, `cargo test --workspace`.
4. Commit and push to `main`.

## CI

`.github/workflows/ci.yml` runs on every push and pull request: version check, lint, typecheck, frontend tests, sidecar build, clippy, Rust tests, and a check that `src/types/generated.ts` is committed.

`.github/workflows/build-installers.yml` runs on pushes to `main`:

1. verifies version alignment;
2. compares the package version with the previous commit;
3. skips installer builds when the version did not change and the release is complete;
4. runs frontend lint/tests and Rust tests;
5. builds the `lmbrain-lite-mcp` binary and stages it as a Tauri sidecar;
6. builds Windows and Linux installers;
7. creates or updates the GitHub Release `v<version>` and uploads the assets.

Assets are published without the space in the product name:

- `LMBrainLite_<version>_x64-setup.exe`
- `LMBrainLite_<version>_x64_en-US.msi`
- `LMBrainLite_<version>_amd64.AppImage`
- `LMBrainLite_<version>_amd64.deb`
- `lmbrain-lite-mcp.exe`, `lmbrain-lite-mcp`

Installer builds include the bundled kit from `kit/.lmbrain-lite/`. A manual run with `force_release` rebuilds every asset for the current version.
