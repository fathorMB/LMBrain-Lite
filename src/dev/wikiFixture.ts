// Dev-only wiki content (#41). The overview is computed from the text as the
// backend does it, so the excerpts, links and backlinks stay consistent.
import type { WikiBacklink, WikiDocument, WikiOverview, WikiPage } from "../types";

const pad = (value: number) => String(value).padStart(2, "0");
const ago = (minutes: number) => {
  const at = new Date(Date.now() - minutes * 60_000);
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}T${pad(at.getHours())}:${pad(at.getMinutes())}`;
};

interface Source {
  path: string;
  /** Minutes since the last change of the file. */
  age: number;
  changedBy?: string;
  text: string;
}

const SOURCES: Source[] = [
  {
    path: ".lmbrain-lite/knowledge/architecture.md",
    age: 95,
    changedBy: "lead",
    text: `# Architecture

Atlas API is a single Fastify service in front of Postgres. The [[codebase-map]] lists the folders, and the [[glossary]] explains the words.

## Request flow

A request goes through four layers. Each layer only calls the layer below it.

\`\`\`
client → api → core → infra
\`\`\`

### The api layer

Routes, validation and the HTTP errors. It never talks to Postgres.

### The core layer

The rules of the domain: sessions, tokens and users. See [[glossary#Session family]].

## Sessions

Refresh tokens rotate per family. A reused token invalidates the whole family. The decision is in the log of [[M-02]].

| Token | Lifetime | Stored |
| --- | --- | --- |
| access | 15 min | no |
| refresh | 30 days | hashed |

## Deployment

The service runs on Fly.io. Staging needs the ATLAS_STAGING_KEY secret; see [[setup-and-run]].
`,
  },
  {
    path: ".lmbrain-lite/knowledge/glossary.md",
    age: 60 * 9,
    changedBy: "lead",
    text: `# Glossary

The words of the project, in one place.

## Session family

All the refresh tokens that come from one sign-in. A reuse closes the family.

## Access token

A short token that the api layer checks on each request. See [[architecture]].
`,
  },
  {
    path: ".lmbrain-lite/knowledge/codebase-map.md",
    age: 60 * 30,
    text: `# Codebase map

Where the code is. Read [[architecture]] first.

- \`src/api\`: routes and validation
- \`src/core\`: domain rules
- \`src/infra\`: Postgres and the queue
`,
  },
  {
    path: ".lmbrain-lite/knowledge/setup-and-run.md",
    age: 60 * 50,
    changedBy: "operator",
    text: `# Setup and run

Run \`pnpm i\` and then \`pnpm dev\`. The tests need Postgres: see [[run-tests]] and the [[architecture]].
`,
  },
  {
    path: ".lmbrain-lite/skills/run-tests.md",
    age: 60 * 24 * 4,
    text: `# Run the test suite

Start the test database, run vitest, and stop the database. Used by [[setup-and-run]].
`,
  },
  {
    path: ".lmbrain-lite/skills/release-checklist.md",
    age: 60 * 24 * 9,
    text: `# Release checklist

Tag, build, smoke test, then announce. A missing [[deploy-runbook]] page is a known gap.
`,
  },
  {
    path: ".lmbrain-lite/milestones/M-02.md",
    age: 12,
    changedBy: "lead",
    text: `# M-02 — Login flow

Users can sign in, stay signed in, and sign out on every device. Background in [[architecture#Sessions]].
`,
  },
  {
    path: ".lmbrain-lite/PROJECT.md",
    age: 60 * 24 * 12,
    text: `# Atlas API

The backend of the Atlas apps. Start with the [[architecture]] and the [[codebase-map]].
`,
  },
  {
    path: ".lmbrain-lite/AGENT.md",
    age: 60 * 24 * 20,
    text: `# Agent contract

How the lead works in this repository. Read PROJECT.md first.
`,
  },
];

const LINK = /\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|([^\]]+))?\]\]/g;
const plain = (line: string) =>
  line
    .replace(LINK, (_m, target: string, label?: string) => (label ?? target).trim())
    .replace(/[`*]/g, "")
    .replace(/^[-#>\s]+/, "")
    .trim();
const nameOf = (path: string) => path.split("/").pop()!.replace(/\.md$/, "");
const folderOf = (path: string) => path.replace(/^\.lmbrain-lite\//, "").split("/").slice(0, -1).join("/");
const bodyOf = (text: string) => text.replace(/^# .*\n/, "");

function excerpt(text: string): string {
  const paragraph = bodyOf(text)
    .split("\n\n")
    .map((block) => block.trim())
    .find((block) => block && !block.startsWith("#") && !block.startsWith("```") && !block.startsWith("|") && !block.startsWith("-"));
  return paragraph ? plain(paragraph.replace(/\n/g, " ")) : "";
}

/** `?mock&wiki=empty` shows the wiki of a new project. */
const emptyWiki = () => new URLSearchParams(window.location.search).get("wiki") === "empty";

export function wikiOverviewFixture(): WikiOverview {
  if (emptyWiki()) return { documents: [] };
  const documents: WikiDocument[] = SOURCES.map((source) => ({
    path: source.path,
    name: nameOf(source.path),
    folder: folderOf(source.path),
    modified: ago(source.age),
    changed_by: source.changedBy ?? null,
    changed_at: source.changedBy ? ago(source.age) : null,
    excerpt: excerpt(source.text),
    words: source.text.split(/\s+/).filter(Boolean).length,
    links: [...new Set([...source.text.matchAll(LINK)].map((match) => match[1]!.trim()))],
    backlinks: [],
  }));
  const byName = new Map(documents.map((document) => [document.name.toLowerCase(), document]));
  for (const source of SOURCES) {
    const seen = new Set<string>();
    for (const line of source.text.split("\n")) {
      for (const match of line.matchAll(LINK)) {
        const target = byName.get(match[1]!.trim().toLowerCase());
        if (!target || target.path === source.path || seen.has(target.path)) continue;
        seen.add(target.path);
        const backlink: WikiBacklink = { source: source.path, source_name: nameOf(source.path), sentence: plain(line) };
        target.backlinks.push(backlink);
      }
    }
  }
  return { documents: documents.sort((a, b) => (b.modified ?? "").localeCompare(a.modified ?? "")) };
}

export function wikiPageFixture(path: string): WikiPage {
  const normalized = path.replace(/\\/g, "/");
  const source = SOURCES.find((item) => normalized.endsWith(item.path));
  const text = source?.text ?? "# Not found\n\nThe mock has no such page.";
  return {
    path,
    name: nameOf(normalized),
    content_html: bodyOf(text),
    frontmatter: {},
    wikilinks: [...text.matchAll(LINK)].map((match) => match[1]!.trim()),
    backlinks: [],
    updated: null,
    word_count: text.split(/\s+/).filter(Boolean).length,
  };
}

export const emptyWikiTree = () => emptyWiki();
