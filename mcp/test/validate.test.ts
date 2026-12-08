import assert from 'node:assert/strict';
import { test } from 'node:test';

import { decodePatch } from '../../web/src/patch/share.ts';
import { validatePatch } from '../src/validate.ts';
import { engineModule } from './engineModule.ts';

const engine = engineModule();
const SITE = 'https://blokdust.example';
const patchOf = (blocks: unknown[], extra: Record<string, unknown> = {}) => ({
  format: 'blokdust.patch',
  version: 2,
  seed: 1,
  blocks,
  ...extra,
});
const powered = [
  { id: 'power', type: 'power.power', x: 0, y: -3 },
  { id: 'tone', type: 'source.tone', x: 0, y: 0 },
];
const messages = (issues: { message: string }[]) => issues.map((issue) => issue.message).join('\n');

void test("SPEC-SHARING-MCP R5a S1: connections are the engine's, with distance and catchment", async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      ...powered,
      { id: 'filter', type: 'fx.filter', x: 6, y: 0 },
      { id: 'far', type: 'source.tone', x: 13, y: 0 },
    ]),
    {
      site: SITE,
      intended: [
        ['tone', 'filter'],
        ['far', 'filter'],
      ],
    },
  );
  const toneFilter = report.connections.find(
    (pair) => [pair.a, pair.b].sort().join() === 'filter,tone',
  );
  assert.deepEqual(toneFilter && [toneFilter.distance, toneFilter.catchment], [6, 6]);
  assert.ok(!report.connections.some((pair) => pair.a === 'far' || pair.b === 'far'));
  assert.equal(report.missing.length, 1);
  assert.deepEqual(
    [
      report.missing[0].a,
      report.missing[0].b,
      report.missing[0].distance,
      report.missing[0].catchment,
    ],
    ['far', 'filter', 7, 6],
  );
});

void test('SPEC-SHARING-MCP R5a: connections nobody asked for are listed', async () => {
  const report = await validatePatch(
    engine,
    patchOf([...powered, { id: 'reverb', type: 'fx.reverb', x: 2, y: 0 }]),
    { site: SITE, intended: [['power', 'tone']] },
  );
  assert.deepEqual(
    report.unexpected.map((pair) => [pair.a, pair.b].sort()),
    [['reverb', 'tone']],
  );
});

void test('SPEC-SHARING-MCP R5a: a wanted pair whose kinds never connect says so', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      { id: 'emitter', type: 'power.emitter', x: 0, y: 0 },
      { id: 'reverb', type: 'fx.reverb', x: 1, y: 0 },
    ]),
    { site: SITE, intended: [['emitter', 'reverb']] },
  );
  assert.match(report.missing[0].reason ?? '', /never connect/);
});

void test('SPEC-SHARING-MCP R5: patches that would not load as meant are errors, naming block and field', async () => {
  const cases: [unknown, RegExp][] = [
    [{ ...patchOf(powered), format: 'other' }, /format/],
    [{ ...patchOf(powered), version: 3 }, /version/],
    [patchOf([{ id: 'a', type: 'fx.nope', x: 0, y: 0 }]), /unknown block type/],
    [patchOf([...powered, { id: 'tone', type: 'fx.reverb', x: 9, y: 9 }]), /duplicate/],
    [patchOf([{ id: 'f', type: 'fx.filter', x: 0, y: 0, params: { colour: 1 } }]), /unknown param/],
    [patchOf([{ id: 'f', type: 'fx.filter', x: 0, y: 0, params: { frequency: 50000 } }]), /range/],
    [
      patchOf([{ id: 'f', type: 'fx.filter', x: 0, y: 0, params: { frequency: 'loud' } }]),
      /number/,
    ],
    [
      patchOf([{ id: 'l', type: 'fx.lfo', x: 0, y: 0, params: { target: 'ghost:frequency' } }]),
      /target/,
    ],
    [patchOf([{ id: 'l', type: 'fx.lfo', x: 0, y: 0, params: { target: 'l:nope' } }]), /target/],
    [patchOf([{ id: 'f', type: 'fx.filter', x: 0.5, y: 0 }]), /whole/],
    [patchOf([{ id: 'f', type: 'fx.filter' }]), /x/],
  ];
  for (const [patch, expected] of cases) {
    const report = await validatePatch(engine, patch, { site: SITE });
    assert.equal(report.valid, false, String(expected));
    assert.match(messages(report.errors), expected);
    assert.equal(report.link, undefined);
  }
});

void test('SPEC-SHARING-MCP R5: sources that never get power and emitters that never fire are warnings', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      { id: 'lonely', type: 'source.tone', x: 0, y: 0 },
      { id: 'emitter', type: 'power.emitter', x: 30, y: 0 },
    ]),
    { site: SITE },
  );
  assert.equal(report.valid, true);
  assert.match(messages(report.warnings), /lonely.*never/);
  assert.match(messages(report.warnings), /emitter.*never/);
});

void test('SPEC-SHARING-MCP R5: an emitter aimed at a source powers it', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      {
        id: 'emitter',
        type: 'power.emitter',
        x: 0,
        y: 0,
        params: { selfPoweredMode: true, rate: 20 },
      },
      { id: 'tone', type: 'source.tone', x: 0, y: -8 },
    ]),
    { site: SITE },
  );
  assert.equal(messages(report.warnings), '');
});

void test('SPEC-SHARING-MCP R5b: a valid patch comes back with a link that opens it unchanged', async () => {
  const patch = patchOf(powered, { meta: { title: 'Hum' } });
  const report = await validatePatch(engine, patch, { site: SITE });
  assert.equal(report.valid, true);
  assert.ok(report.link?.startsWith(`${SITE}/?c=p`));
  const token = new URL(report.link ?? '').searchParams.get('c') ?? '';
  assert.deepEqual(await decodePatch(token), patch);
});

void test('SPEC-SHARING-MCP R5: every built-in preset loads without errors', async () => {
  const { readdirSync, readFileSync } = await import('node:fs');
  const folder = new URL('../../web/src/patch/presets/', import.meta.url);
  const presets = readdirSync(folder).filter((file) => file.endsWith('.blokdust'));
  assert.ok(presets.length > 3);
  for (const file of presets) {
    const report = await validatePatch(
      engine,
      JSON.parse(readFileSync(new URL(file, folder), 'utf8')),
      { site: SITE },
    );
    assert.deepEqual(report.errors, [], file);
  }
});
