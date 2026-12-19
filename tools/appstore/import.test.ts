import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync, statSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { PNG } from 'pngjs';
import { hash, bundleId, locale } from './package.ts';

await test('check mode leaves no cache and reimport never truncates a selected file', (context) => {
  const cwd = mkdtempSync(join(tmpdir(), 'appstore-'));
  context.after(() => {
    rmSync(cwd, { recursive: true, force: true });
  });
  mkdirSync(join(cwd, 'source'));
  const file = 'shot.png';
  const bytes = PNG.sync.write(new PNG({ width: 2732, height: 2048 }), { colorType: 2 });
  const phone = PNG.sync.write(new PNG({ width: 1320, height: 2868 }), { colorType: 2 });
  const manifest = JSON.stringify({
    schemaVersion: 1,
    bundleId,
    locale,
    assets: [
      { kind: 'screenshot', file, sha256: hash(bytes) },
      { kind: 'iphoneLargeScreenshot', file: 'phone.png', sha256: hash(phone) },
    ],
  });
  writeFileSync(join(cwd, 'source', file), bytes);
  writeFileSync(join(cwd, 'source', 'phone.png'), phone);
  writeFileSync(join(cwd, 'source', 'manifest.json'), manifest);
  const run = (...args: string[]) =>
    execFileSync(
      process.execPath,
      [join(import.meta.dirname, 'index.ts'), 'import', 'source', ...args],
      { cwd, stdio: 'pipe' },
    );
  run('--check');
  assert.equal(existsSync(join(cwd, '.cache')), false);
  run();
  const selected = join(cwd, '.cache/appstore', hash(manifest), file);
  const before = statSync(selected);
  run();
  const after = statSync(selected);
  assert.ok(before.ino !== after.ino || before.mtimeMs === after.mtimeMs);
});
