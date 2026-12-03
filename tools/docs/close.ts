// bd docs close: the mechanics of closing a change once its facts are folded into specs and ADRs.
// bd docs show: a closed change's proposal and tasks, from the commit before it was deleted.
import { readFileSync, writeFileSync } from 'node:fs';
import { list, str } from '../lib/frontmatter.ts';
import { prune } from './check.ts';
import {
  CHANGES_DIR,
  adrs,
  git,
  isDoc,
  isGenerated,
  openChanges,
  ownedBy,
  specs,
  trackedTextFiles,
} from './model.ts';
import { stripCitation } from './refs.ts';

export const FOLD_GUIDE = `Fold before closing (AGENTS.md "Docs"; PROCESS-0007):
1. Keep only what the code cannot tell a reader: requirements tests prove (SPEC-X Rn), why a choice was made,
   constraints, owner decisions, external facts. Drop how it was built, file tours, task logs, progress notes.
2. Rules, not values: numbers, defaults, limits and layout sizes stay in the change folder; the code holds them.
   Behaviour → the domain spec's requirements (each one testable, cited by a test). Why → the ADR's Context/Decision.
   Work not done → a new change, or drop it.
3. Write it as the current truth: no "previously", no dates of when it changed, no change IDs.
4. Then run \`pnpm bd docs close <CHG> --apply\`: it accepts its proposed ADRs, makes its draft specs active,
   strips citations of the change, deletes the folder, regenerates the indexes and lowers the budgets.`;

const setStatus = (path: string, status: string) => {
  const text = readFileSync(path, 'utf8');
  writeFileSync(path, text.replace(/^status: .*$/m, `status: ${status}`));
};

export function close(id: string, flags: Set<string>) {
  const changes = openChanges();
  const change = changes.find((candidate) => candidate.id === id);
  if (!change) throw new Error(`${id} is not an open change in ${CHANGES_DIR}`);
  const others = changes.filter((other) => other.id !== id);
  const abandon = flags.has('--abandon');
  const unticked = change.tasks.split('\n').filter((line) => /^\s*- \[ \]/.test(line));
  const ownAdrs = adrs()
    .filter((adr) => list(change.meta.adrs).includes(str(adr.meta.id)))
    .map((adr) => ({
      id: str(adr.meta.id),
      path: adr.path,
      status: str(adr.meta.status),
      alsoOpenIn: ownedBy(others, 'adrs', str(adr.meta.id)),
    }));
  const ownSpecs = specs()
    .filter((spec) => list(change.meta.specs).includes(str(spec.meta.id)))
    .map((spec) => ({
      id: str(spec.meta.id),
      path: spec.path,
      status: str(spec.meta.status),
      alsoOpenIn: ownedBy(others, 'specs', str(spec.meta.id)),
    }));
  const citing = trackedTextFiles().filter(
    ({ file, text }) =>
      !/^(docs\/specs\/changes|tools\/docs)\/|^CHANGELOG\.md$/.test(file) &&
      !isGenerated(text) &&
      text.includes(id),
  );
  const plan = {
    change: id,
    dir: change.dir,
    unticked,
    adrs: ownAdrs,
    specs: ownSpecs,
    citedInDocs: citing.filter(({ file }) => isDoc(file)).map(({ file }) => file),
    citedInCode: citing.filter(({ file }) => !isDoc(file)).map(({ file }) => file),
  };
  if (!flags.has('--apply')) {
    console.error(FOLD_GUIDE.replaceAll('<CHG>', id));
    return { applied: false, ...plan };
  }

  const problems: string[] = [];
  const dirty = git(
    'status',
    '--porcelain',
    '--untracked-files=all',
    '--',
    change.dir,
  ).stdout.trim();
  if (dirty)
    problems.push(`${change.dir} has uncommitted edits; commit or discard them first:\n${dirty}`);
  if (unticked.length && !abandon && !flags.has('--drop-unticked'))
    problems.push(
      `${unticked.length} unticked tasks: finish them, move them to a new change, or pass --drop-unticked`,
    );
  const sole = <T extends { status: string; alsoOpenIn: string[] }>(items: T[], status: string) =>
    items.filter((item) => item.status === status && !item.alsoOpenIn.length);
  if (abandon)
    for (const adr of sole(ownAdrs, 'proposed'))
      problems.push(
        `${adr.path}: proposed only for this change; set it rejected or delete it first`,
      );
  if (problems.length) throw new Error(problems.join('\n'));

  if (!abandon) {
    for (const adr of sole(ownAdrs, 'proposed')) setStatus(adr.path, 'accepted');
    for (const spec of sole(ownSpecs, 'draft')) setStatus(spec.path, 'active');
  }
  const leftovers: string[] = [];
  for (const { file } of citing) {
    const text = readFileSync(file, 'utf8');
    const lines = text
      .split('\n')
      .map((line) => (line.includes(id) ? stripCitation(line, id) : line));
    const next = lines.join('\n');
    if (next !== text) writeFileSync(file, next);
    lines.forEach((line, index) => {
      if (line.includes(id)) leftovers.push(`${file}:${index + 1}: ${line.trim()}`);
    });
  }
  const removed = git('rm', '-r', '-q', change.dir);
  if (removed.status !== 0) throw new Error(`git rm ${change.dir}: ${removed.stderr.trim()}`);
  const index = git('-c', 'core.quotepath=off', 'status', '--porcelain');
  const budget = prune(null);
  return {
    applied: true,
    ...plan,
    leftovers,
    budget: budget.budget,
    touched: index.stdout.split('\n').length - 1,
  };
}

export function show(id: string): string {
  const open = openChanges().find((candidate) => candidate.id === id);
  if (open) return `${readFileSync(`${open.dir}/proposal.md`, 'utf8')}\n${open.tasks}`;
  const number = id.replace('CHG-', '');
  const log = git('log', '--format=%H', '--diff-filter=D', '--name-only', '--', CHANGES_DIR).stdout;
  let commit = '';
  for (const line of log.split('\n')) {
    if (/^[0-9a-f]{40}$/.test(line)) commit = line;
    else if (line.startsWith(`${CHANGES_DIR}/${number}-`) && line.endsWith('/proposal.md')) {
      const tasks = line.replace(/proposal\.md$/, 'tasks.md');
      const read = (path: string) => git('show', `${commit}^:${path}`).stdout;
      return `# closed in ${commit.slice(0, 10)}\n\n${read(line)}\n${read(tasks)}`;
    }
  }
  throw new Error(`no change ${id} in git history`);
}
