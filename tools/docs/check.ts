// The deterministic docs rules (PROCESS-0007). Each finding says what to do about it.
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, normalize } from 'node:path';
import { str } from '../lib/frontmatter.ts';
import {
  CHANGES_DIR,
  OPEN_CHANGE_STATUSES,
  adrs,
  allChangeDirs,
  citations,
  git,
  isDoc,
  isGenerated,
  latestReleaseTag,
  openChanges,
  ownedBy,
  retiredAdrs,
  specs,
  trackedTextFiles,
  type TrackedFile,
} from './model.ts';
import { VALUES_TREES, countValues } from './values.ts';

export const BASELINE = 'tools/docs/baseline.json';
export const BUDGET = 'tools/docs/budget.json';
export const TREES: Record<string, RegExp> = {
  specs: /^docs\/specs\/domains\//,
  decisions: /^docs\/decisions\//,
  architecture: /^docs\/architecture\//,
  engineering: /^docs\/engineering\//,
  reference: /^docs\/reference\//,
  plans: /^docs\/plans\//,
  other: /^(?!docs\/specs\/changes\/)/,
};
const HISTORY =
  /\b(previously|no longer|originally|formerly|used to be|at first|was changed|were changed|we first|earlier (?:we|the|design|plan|version)|owner,? (?:review,? )?\d{4}-\d\d-\d\d|owner review|review \d)\b|\(\d{4}-\d\d-\d\d\)/gi;
const MD_LINK = /\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
const REPO_PATH =
  /`((?:engine|web|tools|docs|plugin|server|tests|blocks|shared|glossary|cmake|assets)\/[\w./@-]+)`/g;

type Counts = Record<string, number>;
export interface Baseline {
  citations: Counts;
  history: Counts;
  values: Counts;
}
const KINDS = ['citations', 'history', 'values'] as const;
const EMPTY: Baseline = { citations: {}, history: {}, values: {} };
const readJson = <T>(file: string, empty: T): T =>
  existsSync(file) ? (JSON.parse(readFileSync(file, 'utf8')) as T) : empty;
export const writeJson = (file: string, value: unknown) => {
  writeFileSync(file, JSON.stringify(value, null, 2) + '\n');
};
const sorted = (counts: Counts) =>
  Object.fromEntries(Object.entries(counts).sort(([a], [b]) => a.localeCompare(b)));

export const treeOf = (file: string) =>
  Object.keys(TREES).find((tree) => TREES[tree].test(file)) ?? 'other';
const ignored = (path: string) =>
  [path, path + '/'].some(
    (candidate) => git('check-ignore', '-q', '--no-index', candidate).status === 0,
  );
const words = (text: string) => text.split(/\s+/).filter(Boolean).length;

export interface Measure {
  citations: Counts;
  history: Counts;
  values: Counts;
  words: Counts;
}

export function measure(files: TrackedFile[], openIds: Set<string>): Measure {
  const result: Measure = { citations: {}, history: {}, values: {}, words: {} };
  for (const { file, text } of files) {
    if (isGenerated(text)) continue;
    const closed = citations(text).filter(({ id }) => !openIds.has(id)).length;
    if (closed && !isDoc(file) && !file.startsWith('tools/docs/')) result.citations[file] = closed;
    if (!isDoc(file)) continue;
    const unquoted = text.replace(/"[^"]{0,300}"|“[^”]{0,300}”/g, '');
    const history = [...unquoted.matchAll(HISTORY)].length;
    if (history && /^docs\/(specs\/domains|decisions)\//.test(file)) result.history[file] = history;
    const values = VALUES_TREES.test(file) ? countValues(text) : 0;
    if (values) result.values[file] = values;
    const tree = treeOf(file);
    if (!file.startsWith(CHANGES_DIR)) result.words[tree] = (result.words[tree] ?? 0) + words(text);
  }
  return result;
}

export function check(release?: { ref: string; tag: string }): {
  findings: string[];
  summary: Record<string, unknown>;
} {
  const findings: string[] = [];
  const changes = openChanges();
  const openIds = new Set(changes.map((change) => change.id));
  const allAdrs = adrs();
  const retired = retiredAdrs(allAdrs);
  const files = trackedTextFiles();

  for (const change of changes) {
    const status = str(change.meta.status);
    if (!OPEN_CHANGE_STATUSES.includes(status))
      findings.push(
        `${change.dir}: status '${status}'. A change folder is open work only: close it with \`pnpm bd docs close ${change.id}\``,
      );
  }
  const everUsed = [...allChangeDirs()];
  for (const change of changes) {
    const own = change.dir.slice(CHANGES_DIR.length + 1);
    const clash = everUsed.filter((name) => name.slice(0, 4) === own.slice(0, 4) && name !== own);
    if (clash.length)
      findings.push(
        `${change.dir}: ${change.id} was already used by ${clash.join(', ')}. Renumber it with the next free ID`,
      );
  }
  for (const adr of allAdrs) {
    const id = str(adr.meta.id);
    if (str(adr.meta.status) === 'superseded')
      findings.push(
        `${adr.path}: superseded. Delete the file; the ADR that replaces it lists ${id} in \`supersedes:\``,
      );
    if (str(adr.meta.status) === 'proposed' && !ownedBy(changes, 'adrs', id).length)
      findings.push(
        `${adr.path}: proposed, but no open change lists it. Accept it if it shipped; otherwise reject or delete it`,
      );
  }
  for (const spec of specs())
    if (str(spec.meta.status) === 'draft' && !ownedBy(changes, 'specs', str(spec.meta.id)).length)
      findings.push(`${spec.path}: draft, but no open change lists it. Make it active`);

  for (const { file, text } of files) {
    if (!isDoc(file) || isGenerated(text)) continue;
    for (const { line, id } of citations(text))
      if (!openIds.has(id))
        findings.push(
          `${file}:${line}: cites ${id}, which is closed. Cite the spec requirement or ADR instead (\`pnpm bd docs show ${id}\`)`,
        );
    const ownId = /^id: (\S+)/m.exec(text)?.[1] ?? '';
    text.split('\n').forEach((lineText, index) => {
      for (const [old, by] of retired)
        if (old !== ownId)
          if (new RegExp(`\\b${old}\\b`).test(lineText) && !lineText.startsWith('supersedes:'))
            findings.push(`${file}:${index + 1}: cites ${old}, which ${by} replaced`);
      for (const match of lineText.matchAll(REPO_PATH)) {
        const path = match[1].replace(/[.:,]+$/, '');
        if (!/[*{}<>]|NNNN|X\.Y/.test(path) && !existsSync(path) && !ignored(path))
          findings.push(`${file}:${index + 1}: \`${path}\` does not exist`);
      }
      for (const match of lineText.matchAll(MD_LINK)) {
        const target = match[1].replace(/[#?].*$/, '');
        if (!target || /^[a-z][\w+.-]*:/i.test(target) || /[*{}<>]|NNNN/.test(target)) continue;
        const path = normalize(
          target.startsWith('/') ? target.slice(1) : join(dirname(file), decodeURI(target)),
        );
        if (!existsSync(path) && !ignored(path))
          findings.push(`${file}:${index + 1}: link to \`${match[1]}\` does not exist`);
      }
    });
  }

  const tag = release?.tag ?? latestReleaseTag();
  const upcoming = `v${readJson<{ version: string }>('package.json', { version: '' }).version}`;
  if (tag)
    for (const change of changes) {
      const carried = str(change.meta.carried);
      if (carried === upcoming && carried !== latestReleaseTag()) continue;
      if (carried && git('rev-parse', '-q', '--verify', `refs/tags/${carried}`).status !== 0) {
        findings.push(`${change.dir}: carried: ${carried} is not a release tag`);
        continue;
      }
      const ref = release?.ref ?? tag;
      const range = carried ? `${carried}..${ref}` : ref;
      const shipped = git('log', range, '--format=%h', `--grep=${change.id}`).stdout.trim();
      if (shipped)
        findings.push(
          `${change.dir}: commits citing ${change.id} shipped in ${tag}${carried ? ` after ${carried}` : ''}. Close it, or fold what shipped and set \`carried: ${tag}\``,
        );
    }

  const now = measure(files, openIds);
  const baseline = { ...EMPTY, ...readJson<Partial<Baseline>>(BASELINE, {}) };
  const budget = readJson<Counts>(BUDGET, {});
  const advice = {
    citations: 'citations of closed changes. Cite specs or ADRs',
    history: 'history words. Docs state what is true now; git keeps the past',
    values:
      'numbers. State the rule; the code holds the value (numbers may stay in a change folder until it closes)',
  };
  for (const key of KINDS)
    for (const [file, count] of Object.entries(now[key]))
      if (count > (baseline[key][file] ?? 0))
        findings.push(
          `${file}: ${count} ${advice[key].replace('. ', ` (baseline ${baseline[key][file] ?? 0}). `)}`,
        );
  for (const [tree, count] of Object.entries(now.words))
    if (count > (budget[tree] ?? 0))
      findings.push(
        `docs ${tree}: ${count} words, budget ${budget[tree] ?? 0}. Cut what the code already says; raise only on purpose with \`pnpm bd docs raise ${tree}\``,
      );

  const lowerable = Object.entries(now.words).filter(
    ([tree, count]) => count < (budget[tree] ?? 0),
  );
  return {
    findings,
    summary: {
      openChanges: changes.length,
      words: now.words,
      citationsInCode: Object.values(now.citations).reduce((a, b) => a + b, 0),
      values: Object.values(now.values).reduce((a, b) => a + b, 0),
      lowerable: lowerable.map(([tree]) => tree),
    },
  };
}

export function prune(raise: string | null) {
  const changes = openChanges();
  const now = measure(trackedTextFiles(), new Set(changes.map((change) => change.id)));
  const old = readJson<Partial<Baseline>>(BASELINE, {});
  const lower = (current: Counts, previous: Counts, fresh: boolean) =>
    sorted(
      Object.fromEntries(
        Object.entries(current).map(([key, count]) => [
          key,
          fresh ? count : Math.min(count, previous[key] ?? 0),
        ]),
      ),
    );
  const fresh = !existsSync(BASELINE);
  writeJson(
    BASELINE,
    Object.fromEntries(
      KINDS.map((key) => [key, lower(now[key], old[key] ?? {}, fresh || !old[key])]),
    ),
  );
  const budget = readJson<Counts>(BUDGET, {});
  const next: Counts = {};
  for (const tree of Object.keys(TREES)) {
    const count = now.words[tree] ?? 0;
    next[tree] = tree === raise || !(tree in budget) ? count : Math.min(count, budget[tree]);
  }
  writeJson(BUDGET, next);
  return { baseline: BASELINE, budget: next };
}
