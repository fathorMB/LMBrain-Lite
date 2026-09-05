// Publishes the updater manifest for a release.
//
// The repository is private, so the manifest cannot point at browser download
// URLs: it has to reference the REST asset endpoint, which accepts a token.
// Those asset ids only exist once the bundles are uploaded, so this runs after
// the platform builds rather than inside them.

import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

const repository = process.env.REPO;
const version = process.env.VERSION;
if (!repository || !version) {
  throw new Error("REPO and VERSION are required");
}
const tag = `v${version}`;

// Keys are the `<os>-<arch>` strings tauri-plugin-updater looks up; the values
// are the bundles it knows how to install on that platform.
const TARGETS = {
  "windows-x86_64": `LMBrainLite_${version}_x64-setup.exe`,
  "linux-x86_64": `LMBrainLite_${version}_amd64.AppImage`,
};

function gh(args, options = {}) {
  return execFileSync("gh", args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, ...options });
}

const release = JSON.parse(gh(["api", `repos/${repository}/releases/tags/${tag}`]));
const assets = new Map(release.assets.map((asset) => [asset.name, asset.id]));

const platforms = {};
const missing = [];
for (const [target, bundle] of Object.entries(TARGETS)) {
  const bundleId = assets.get(bundle);
  const signatureId = assets.get(`${bundle}.sig`);
  if (bundleId === undefined) missing.push(bundle);
  if (signatureId === undefined) missing.push(`${bundle}.sig`);
  if (bundleId === undefined || signatureId === undefined) continue;

  // The signature is a small detached text file; read it back through the same
  // asset endpoint the client will use, so a mis-specified Accept shows up here
  // rather than on an operator's machine.
  const signature = gh([
    "api",
    "-H",
    "Accept: application/octet-stream",
    `repos/${repository}/releases/assets/${signatureId}`,
  ]).trim();
  if (!signature) throw new Error(`Signature asset for ${bundle} is empty`);

  platforms[target] = {
    url: `https://api.github.com/repos/${repository}/releases/assets/${bundleId}`,
    signature,
  };
}

if (missing.length > 0) {
  throw new Error(
    `Release ${tag} is missing updater assets: ${missing.join(", ")}. ` +
      "The build job must run with the signing secrets so every bundle gets its .sig.",
  );
}

const manifest = {
  version,
  notes: release.body?.trim() || `LMBrain Lite ${version}`,
  pub_date: release.published_at ?? new Date().toISOString(),
  platforms,
};

const path = join(process.env.RUNNER_TEMP ?? tmpdir(), "latest.json");
writeFileSync(path, `${JSON.stringify(manifest, null, 2)}\n`, "utf8");
gh(["release", "upload", tag, path, "--clobber"], { stdio: "inherit" });

console.log(`Published latest.json for ${tag} with ${Object.keys(platforms).join(", ")}.`);
