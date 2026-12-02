// Strips a closed change's ID where it is only a citation; other uses are left for a person.
const QUALIFIER = String.raw`(?: tasks? [\w./]+| \d+(?:\.\d+)+(?:/\d+(?:\.\d+)+)*)?`;

export function stripCitation(line: string, id: string): string {
  const cite = id + QUALIFIER;
  return line
    .replace(new RegExp(String.raw` ?\(${cite}\)`, 'g'), '')
    .replace(new RegExp(String.raw`\(${cite}, `, 'g'), '(')
    .replace(new RegExp(String.raw`, ${cite}(?=[),;\]])`, 'g'), '')
    .replace(new RegExp(String.raw`\[${cite}, `, 'g'), '[')
    .replace(new RegExp(String.raw`${cite}, (?=[A-Z]+-\d|SPEC-|owner)`, 'g'), '')
    .replace(new RegExp(String.raw`, ${cite}: `, 'g'), ': ')
    .replace(new RegExp(String.raw`(^|[\s"'\x60*/#(])${cite}: `, 'g'), '$1')
    .replace(new RegExp(String.raw`(["'\x60])${cite} `, 'g'), '$1')
    .replace(new RegExp(String.raw`\b${cite} — `, 'g'), '');
}

const CASES: [string, string, string][] = [
  [
    '// Looking into a Stage block (CHG-0021, UI-0009).',
    'CHG-0021',
    '// Looking into a Stage block (UI-0009).',
  ],
  [
    'elected blocks go inside a new Stage block (CHG-0021).',
    'CHG-0021',
    'elected blocks go inside a new Stage block.',
  ],
  ['  // CHG-0016: its beam is gated', 'CHG-0016', '  // its beam is gated'],
  ['TEST_CASE("CHG-0018 LFO: shapes")', 'CHG-0018', 'TEST_CASE("LFO: shapes")'],
  ['// ---- samples (CHG-0004 3.6/3.7): loaded', 'CHG-0004', '// ---- samples: loaded'],
  [
    '// The first launch (owner, 2026-11-13, CHG-0013): the',
    'CHG-0013',
    '// The first launch (owner, 2026-11-13): the',
  ],
  ['/** PLUGIN-0003, CHG-0004: right-clicking', 'CHG-0004', '/** PLUGIN-0003: right-clicking'],
  ['(CHG-0025 task 12c). It must', 'CHG-0025', '. It must'],
  ['adrs: [CHG-0001, UI-0002]', 'CHG-0001', 'adrs: [UI-0002]'],
  ['see CHG-0025 for why', 'CHG-0025', 'see CHG-0025 for why'],
];

export function selftest(): { passed: number; failed: string[] } {
  const failed = CASES.filter(([line, id, want]) => stripCitation(line, id) !== want).map(
    ([line, id, want]) =>
      `${line} → ${JSON.stringify(stripCitation(line, id))}, want ${JSON.stringify(want)} (${id})`,
  );
  return { passed: CASES.length - failed.length, failed };
}
