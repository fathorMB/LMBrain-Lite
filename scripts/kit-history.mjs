// Writes lmbrain-core/src/kit_history.json: the SHA-256 of each kit file in
// each released kit (the `v*` git tags) and in the kit of the working tree.
// The kit migration uses it to know that a file is a pristine copy of some
// release, also when the baseline of the project is old or missing.
//
// The digest is taken after CRLF → LF, like `digest` in kit_migration.rs:
// git can check the kit out with CRLF line endings.
//
// Run it after each change in kit/.lmbrain-lite/:
//   node scripts/kit-history.mjs
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const KIT = "kit/.lmbrain-lite";
const OUTPUT = resolve(root, "lmbrain-core", "src", "kit_history.json");

function digest(buffer) {
  const text = Buffer.from(buffer.toString("binary").replace(/\r\n/g, "\n"), "binary");
  return createHash("sha256").update(text).digest("hex");
}

function git(args) {
  return execFileSync("git", args, { cwd: root, maxBuffer: 64 * 1024 * 1024 });
}

function sorted(object) {
  return Object.fromEntries(Object.entries(object).sort(([a], [b]) => a.localeCompare(b)));
}

function tagged(tag) {
  const paths = git(["ls-tree", "-r", "--name-only", tag, "--", `${KIT}/`]).toString("utf8").split("\n").filter(Boolean);
  const files = {};
  for (const path of paths) files[path.slice(KIT.length + 1)] = digest(git(["show", `${tag}:${path}`]));
  const version = git(["show", `${tag}:${KIT}/VERSION`]).toString("utf8").replace(/^﻿/, "").trim();
  return [version, sorted(files)];
}

function walk(directory, files = []) {
  for (const name of readdirSync(directory)) {
    const path = join(directory, name);
    if (statSync(path).isDirectory()) walk(path, files);
    else files.push(path);
  }
  return files;
}

function working() {
  const base = resolve(root, KIT);
  const files = {};
  for (const path of walk(base)) files[relative(base, path).replace(/\\/g, "/")] = digest(readFileSync(path));
  const version = readFileSync(join(base, "VERSION"), "utf8").replace(/^﻿/, "").trim();
  return [version, sorted(files)];
}

const tags = git(["tag", "--list", "v*"]).toString("utf8").split("\n").filter(Boolean);
const [current, files] = working();
const compareVersions = (a, b) => a.localeCompare(b, undefined, { numeric: true });
// Keep older kit digests when the build that shipped them has no local tag.
const recorded = existsSync(OUTPUT) ? JSON.parse(readFileSync(OUTPUT, "utf8")).versions : {};
const versions = Object.fromEntries(Object.entries(recorded).filter(([version]) => compareVersions(version, current) < 0));
for (const tag of tags) {
  const [version, files] = tagged(tag);
  versions[version] = files;
}
// The kit of the working tree wins over a tag with the same version.
versions[current] = files;

const ordered = Object.fromEntries(Object.entries(versions).sort(([a], [b]) => compareVersions(a, b)));
writeFileSync(OUTPUT, `${JSON.stringify({ generated_by: "scripts/kit-history.mjs", versions: ordered }, null, 2)}\n`);
console.log(`Wrote ${relative(root, OUTPUT)}: ${Object.keys(ordered).join(", ")}`);
