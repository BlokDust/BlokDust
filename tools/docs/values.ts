// Numbers in a doc are values the code holds; docs state rules (PROCESS-0007). An ADR keeps
// the numbers it was decided on.
const EXEMPT_SECTIONS = /^## (Context|Evidence|Alternatives considered)\s*$/;
const NUMBER = /(?<![\w.\-#/:@$])\d+(?:[.,]\d+)*(?![\w-]*\d)(?!\.\d)/g;

export const VALUES_TREES = /^docs\/(specs\/domains|decisions|architecture)\//;

export function countValues(text: string): number {
  const body = text.replace(/^---\n[\s\S]*?\n---\n/, '');
  let exempt = false;
  let count = 0;
  for (const line of body.split('\n')) {
    if (line.startsWith('## ')) exempt = EXEMPT_SECTIONS.test(line);
    if (exempt || line.startsWith('#')) continue;
    const prose = line
      .replace(/^\s*\d+\.\s/, '')
      .replace(/\]\([^)]*\)/g, ']')
      .replace(/"[^"]{0,300}"|“[^”]{0,300}”/g, '');
    count += [...prose.matchAll(NUMBER)].length;
  }
  return count;
}

const CASES: [string, number][] = [
  ["Pinch zoom stays within the zoom buttons' range.", 0],
  ['Zoom follows the spread within 0.15×–4×.', 2],
  ['A Pulse lasts 0.15 s; at most 16 wait.', 2],
  ['- **R10f.** per SPEC-SIMULATION R2a and SIMULATION-0005, v1 and v2.', 0],
  ['1. First step of 3', 1],
  ['Released in v2.1.5 at [link](docs/x-0001.md).', 0],
  ['The button reads "SAVED 2 PATCHES".', 0],
  ['---\nupdated: 2026-12-03\n---\n## Context\nIt took 3 ms.\n## Decision\nAt 240 Hz.', 1],
];

export function valuesSelftest(): { passed: number; failed: string[] } {
  const failed = CASES.filter(([text, want]) => countValues(text) !== want).map(
    ([text, want]) => `values: ${JSON.stringify(text)} → ${countValues(text)}, want ${want}`,
  );
  return { passed: CASES.length - failed.length, failed };
}
