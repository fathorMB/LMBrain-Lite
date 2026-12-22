import type {
  CodeAreaRow,
  CodeFile,
  CodeFunction,
  CodeNote,
  CodeSnapshot,
  CodeSnapshotHead,
} from "../types";
import { PACK, type PackPoint } from "./codeAnalysisPack.generated";

// The data of the Code analysis page for the browser preview (`?mock`) and
// for the tests: 24 milestone snapshots of a synthetic project. The last
// snapshot has full detail; the others have lines only, as rebuilt history has.

const LAST = PACK.timeline.length - 1;
const HEALTH = new Map(PACK.health.map((row) => [row.dimension, row.score]));

function functionsOf(path: string): CodeFunction[] {
  return PACK.complexity
    .filter((item) => item.file === path)
    .map((item) => ({
      name: item.function,
      file: item.file,
      line: item.line,
      lines: item.lines,
      cognitive: item.cognitive,
      cyclomatic: item.cyclomatic,
      maintainability: item.maintainability,
    }));
}

function filesAt(point: PackPoint, full: boolean): CodeFile[] {
  const files: CodeFile[] = [];
  PACK.files.forEach((file, index) => {
    const code = point.code[index] ?? 0;
    const testCode = point.test[index] ?? 0;
    if (code + testCode === 0) return;
    const row: CodeFile = {
      path: file.path,
      language: file.lang,
      category: code === 0 ? "test" : "prod",
      area: file.area,
      code,
      test_code: testCode,
      comments: Math.round(code * 0.08),
      tests: Math.round(testCode / 38),
    };
    if (full) {
      row.commits = file.commits;
      row.functions = file.fn;
      row.max_cognitive = file.cogMax;
      row.max_cyclomatic = Math.round(file.cogMax / 3.5);
      const top = functionsOf(file.path);
      if (top.length > 0) row.top_functions = top;
    }
    files.push(row);
  });
  return files;
}

function areasOf(files: CodeFile[]): CodeAreaRow[] {
  return PACK.areas
    .map((area) => {
      const own = files.filter((file) => file.area === area.id);
      const languages = new Map<string, number>();
      for (const file of own) languages.set(file.language, (languages.get(file.language) ?? 0) + file.code);
      return {
        id: area.id,
        name: area.name,
        description: area.desc,
        files: own.length,
        code: own.reduce((sum, file) => sum + file.code, 0),
        test_code: own.reduce((sum, file) => sum + file.test_code, 0),
        tests: own.reduce((sum, file) => sum + file.tests, 0),
        languages: [...languages].map(([language, code]) => ({ language, code })),
      };
    })
    .filter((area) => area.files > 0);
}

function snapshotAt(index: number, current: boolean): CodeSnapshot {
  const point = PACK.timeline[index] ?? (PACK.timeline[LAST] as PackPoint);
  const full = index === LAST;
  const files = filesAt(point, full);
  const languages = new Map<string, { files: number; code: number }>();
  for (const file of files) {
    const row = languages.get(file.language) ?? { files: 0, code: 0 };
    row.files += 1;
    row.code += file.code + file.test_code;
    languages.set(file.language, row);
  }
  const ids = PACK.areas.map((area) => area.id);
  return {
    schema_version: 1,
    detail: full ? "full" : "lines",
    milestone: current ? null : point.m,
    commit: point.commit,
    created: `${point.date}T18:00`,
    areas_hash: "fixture",
    unmapped_count: 0,
    quality_missing: full ? null : "This snapshot is from the git history: it has lines only.",
    totals: {
      prod_code: point.prod,
      test_code: point.testCode,
      comment_lines: Math.round(point.prod * 0.08),
      blank_lines: Math.round(point.prod * 0.12),
      spike_code: 0,
      tooling_code: 0,
      docs_lines: 0,
      source_files: point.files,
      tests: point.tests,
      // The first snapshots are from before 1.4.1: they have no data total.
      ...(index >= 2 ? { data_lines: 1840 + index * 60 } : {}),
    },
    languages: [...languages].map(([language, row]) => ({
      language,
      category: "prod",
      files: row.files,
      code: row.code,
      comments: Math.round(row.code * 0.08),
      blanks: Math.round(row.code * 0.12),
    })),
    areas: areasOf(files),
    files,
    git: full
      ? {
          commits: 412,
          ignored_commits: 9,
          coupling_max_commit_files: 30,
          coupling: PACK.coupling.map((pair) => ({ a: pair.a, b: pair.b, shared: pair.n, strength: pair.s })),
        }
      : null,
    quality: full
      ? {
          functions: PACK.summary.functions,
          cyclomatic_over_15: 41,
          cognitive_over_30: 63,
          median_maintainability: PACK.summary.median_maintainability,
          dead_functions: 0,
          health: {
            acyclicity: HEALTH.get("acyclicity") ?? 1,
            depth: HEALTH.get("depth") ?? 1,
            equality: HEALTH.get("equality") ?? 1,
            redundancy: HEALTH.get("redundancy") ?? 1,
            modularity: HEALTH.get("modularity") ?? 1,
            score: 0.74,
          },
          top_functions: PACK.complexity.map((item) => ({
            name: item.function,
            file: item.file,
            line: item.line,
            lines: item.lines,
            cognitive: item.cognitive,
            cyclomatic: item.cyclomatic,
            maintainability: item.maintainability,
          })),
          dead: [],
          area_matrix: {
            areas: ids,
            counts: ids.map((source) =>
              ids.map((target) => PACK.links.find((link) => link.s === source && link.t === target)?.n ?? 0),
            ),
          },
        }
      : null,
    dependencies: [],
    milestones: { statuses: [], tasks_total: 0, tasks_done: 0, tasks_blocked: 0 },
    metrics: full ? [{ key: "bundle_kb", label: "Bundle size", value: 842, unit: "kB", updated: point.date, by: "lead" }] : [],
  };
}

export const CODE_FIXTURE_LAST_MILESTONE = (PACK.timeline[LAST] as PackPoint).m;

/** `get_code_history`: the head of each milestone snapshot, oldest first. */
export function codeHistoryFixture(): CodeSnapshotHead[] {
  return PACK.timeline.map((_, index) => {
    const snapshot = snapshotAt(index, false);
    return {
      detail: snapshot.detail,
      milestone: snapshot.milestone,
      commit: snapshot.commit,
      created: snapshot.created,
      areas_hash: snapshot.areas_hash,
      unmapped_count: snapshot.unmapped_count,
      quality_missing: snapshot.quality_missing,
      totals: snapshot.totals,
    };
  });
}

/** `get_code_snapshot`: a milestone snapshot, or the current one for `null`. */
export function codeSnapshotFixture(milestone: string | null): CodeSnapshot | null {
  if (milestone === null) return snapshotAt(LAST, true);
  const index = PACK.timeline.findIndex((point) => point.m === milestone);
  return index < 0 ? null : snapshotAt(index, false);
}

const NOTE: CodeNote = {
  milestone: CODE_FIXTURE_LAST_MILESTONE,
  updated: "2026-11-09",
  by: "lead",
  steps: [
    {
      title: "From 3,164 to 52,592 lines in 24 milestones",
      figure: "52,592",
      body: "The production code is in **10 areas**. The three largest are **App shell and UI**, **Map rendering** and **Routing**. Change the **lens** to see the same code by complexity, by churn or by tests.",
      focus: { chapter: "map", lens: "area" },
    },
    {
      title: "The largest step: +4,095 lines",
      figure: "+4,095",
      body: "M-03 added routing, geocoding and import in one milestone. After that, the growth is regular: **+2,243 lines** for each milestone on average. Push the play button to see the history again.",
      focus: { chapter: "growth" },
    },
    {
      title: "Localization has 3,426 lines and no tests",
      figure: "0%",
      body: "The **Tests** lens colours each area by its share of test code. **Localization** is at zero. **App shell** and **Plugins** have no tests also. Proposal: a test that compares the keys of `i18n.ts` with the keys of each language.",
      focus: { chapter: "map", lens: "tests", area: "i18n" },
    },
    {
      title: "solver.rs is the hottest point",
      figure: "291",
      body: "`solve_inner` has a cognitive complexity of **291** in 488 lines, and 11 commits changed it. `main.ts`, `panels.ts` and `view.ts` are in the same zone: many commits and long functions. They are the first candidates for a refactoring.",
      focus: { chapter: "risk", file: "engine/src/routing/solver.rs", function: "solve_inner" },
    },
    {
      title: "The dependencies have cycles",
      figure: "0.34",
      body: "The **acyclicity** dimension is 0.34: there are dependency cycles between the files. **Export → Map rendering** is the strongest link, with 341 references. **Equality** is low also, 0.43: a small number of very large files contain much of the code.",
      focus: { chapter: "structure", area: "export" },
    },
    {
      title: "i18n.ts changes together with almost everything",
      figure: "54%",
      body: "`i18n.ts` and `styles.css` change in the same commit in **54%** of the cases, and `i18n.ts` changes frequently with `main.ts` also. Each new function changes the strings: this is usual, but it makes the commits large.",
      focus: { chapter: "coupling", pair: ["app/src/i18n.ts", "app/src/styles.css"] },
    },
  ],
};

/** `get_code_note`: the lead wrote notes for the last milestone only. */
export function codeNoteFixture(milestone: string | null): CodeNote | null {
  if (milestone === null) return { ...NOTE, milestone: null };
  return milestone === CODE_FIXTURE_LAST_MILESTONE ? NOTE : null;
}
