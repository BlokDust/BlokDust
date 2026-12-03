// bd docs: docs hold only what code cannot tell, and change folders only open work (PROCESS-0007).
import { spawnSync } from 'node:child_process';
import { check, prune } from './check.ts';
import { close, show } from './close.ts';
import { selftest } from './refs.ts';
import { valuesSelftest } from './values.ts';

const [command = 'check', ...rest] = process.argv.slice(2);
const flags = new Set(rest.filter((arg) => arg.startsWith('--')));
const id = rest.find((arg) => /^CHG-\d{4}$/.test(arg)) ?? '';
const fail = (message: string): never => {
  console.error(message);
  process.exit(1);
};

try {
  if (command === 'check') {
    const at = rest.indexOf('--release');
    const { findings, summary } = check(at >= 0 ? { ref: 'HEAD', tag: rest[at + 1] } : undefined);
    for (const finding of findings) console.error(finding);
    const [refs, values] = [selftest(), valuesSelftest()];
    const test = {
      passed: refs.passed + values.passed,
      failed: [...refs.failed, ...values.failed],
    };
    for (const failure of test.failed) console.error(`selftest: ${failure}`);
    console.log(JSON.stringify({ findings: findings.length, selftest: test.passed, ...summary }));
    if (findings.length || test.failed.length) process.exit(1);
  } else if (command === 'close') {
    if (!id) fail('usage: bd docs close CHG-NNNN [--apply] [--drop-unticked | --abandon]');
    const result = close(id, flags);
    if (result.applied) spawnSync(process.execPath, ['tools/bd.ts', 'index'], { stdio: 'ignore' });
    console.log(JSON.stringify(result, null, 2));
  } else if (command === 'show') {
    if (!id) fail('usage: bd docs show CHG-NNNN');
    console.log(show(id));
  } else if (command === 'prune') {
    console.log(JSON.stringify(prune(null)));
  } else if (command === 'raise') {
    if (!rest[0]) fail('usage: bd docs raise <tree>');
    console.log(JSON.stringify(prune(rest[0])));
  } else {
    fail('usage: bd docs check | close CHG-NNNN [--apply] | show CHG-NNNN | prune | raise <tree>');
  }
} catch (error) {
  fail((error as Error).message);
}
