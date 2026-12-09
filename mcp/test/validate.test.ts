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

void test('SPEC-SHARING-MCP R5: Stages are not made here: macros and Stage blocks are errors', async () => {
  const report = await validatePatch(
    engine,
    patchOf([...powered, { id: 'stage', type: 'source.stage', x: 6, y: 0 }], {
      macros: [{ block: 'stage', blocks: [{ id: 'inner', type: 'source.tone', x: 0, y: 0 }] }],
    }),
    { site: SITE },
  );
  const text = messages(report.errors);
  assert.match(text, /leave out macros/);
  assert.match(text, /unknown block type "source\.stage"/);
  assert.equal(report.link, undefined);
});

void test('SPEC-SHARING-MCP R5: a boolean in a ranged param is range-checked as 0 or 1', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      ...powered,
      { id: 'filter', type: 'fx.filter', x: 3, y: 0, params: { frequency: true } },
    ]),
    { site: SITE },
  );
  assert.match(messages(report.errors), /filter\.frequency = 1 is out of range/);
});

void test('SPEC-SHARING-MCP R5a: two blocks of the same type that connect are not called never-connecting', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      { id: 'lfo', type: 'fx.lfo', x: 0, y: 0 },
      { id: 'lfo2', type: 'fx.lfo', x: 30, y: 0 },
    ]),
    { site: SITE, intended: [['lfo', 'lfo2']] },
  );
  assert.match(report.missing[0]?.reason ?? '', /cells apart/);
});

void test('SPEC-SHARING-MCP R5: a patch over the size limit is an error before the engine runs', async () => {
  const report = await validatePatch(
    engine,
    patchOf(powered, { meta: { notes: 'x'.repeat(70 * 1024) } }),
    { site: SITE },
  );
  assert.match(messages(report.errors), /over the \d+ KiB limit/);
});

void test('SPEC-SHARING-MCP R5: params without a slider are range-checked by their manifest bounds', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      ...powered,
      { id: 'env', type: 'fx.envelope', x: 3, y: 0, params: { sustain: 2 } },
      { id: 'eq', type: 'fx.eq', x: -3, y: 0, params: { frequency_2: 30000 } },
      { id: 'scuzz', type: 'fx.scuzz', x: 0, y: 3, params: { waveform: 9 } },
    ]),
    { site: SITE },
  );
  const text = messages(report.errors);
  for (const field of ['env.sustain', 'eq.frequency_2', 'scuzz.waveform'])
    assert.match(text, new RegExp(`${field.replace('.', '\\.')} = \\d+ is out of range`));
});

void test('SPEC-SHARING-MCP R5: a keyboard with no glide is valid', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      { id: 'keys', type: 'input.computer-keyboard', x: 0, y: -3, params: { glide: 0 } },
      { id: 'tone', type: 'source.tone', x: 0, y: 0 },
    ]),
    { site: SITE },
  );
  assert.deepEqual(report.errors, []);
});

void test('SPEC-SHARING-MCP R5: Audio In needs no power, so it gets no silence warning', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      { id: 'in', type: 'source.audio-in', x: 0, y: 0 },
      { id: 'reverb', type: 'fx.reverb', x: 3, y: 0 },
    ]),
    { site: SITE },
  );
  assert.deepEqual(report.warnings, []);
});

const stacked = (count: number) =>
  Array.from({ length: count }, (_, index) => ({
    id: `t${index}`,
    type: 'source.tone',
    x: 0,
    y: 0,
  }));

void test('SPEC-SHARING-MCP R5: more blocks than one engine world holds is an error', async () => {
  const report = await validatePatch(engine, patchOf(stacked(513)), { site: SITE });
  assert.match(messages(report.errors), /more than \d+ is more than the engine holds/);
  assert.deepEqual(report.connections, []);
});

void test('SPEC-SHARING-MCP R5: a crowded patch gets a bounded report', async () => {
  const report = await validatePatch(engine, patchOf(stacked(500)), { site: SITE });
  assert.ok(report.warnings.length <= 101, `${report.warnings.length} warnings`);
  assert.match(report.warnings.at(-1)?.message ?? '', /more warnings/);
});

void test('SPEC-SHARING-MCP R5: a SampleGen recipe bigger than the app makes is an error', async () => {
  const voice = { VoiceType: 0, Sequence: [] };
  const report = await validatePatch(
    engine,
    patchOf([
      ...powered,
      {
        id: 'gen',
        type: 'source.sample-gen',
        x: 3,
        y: 0,
        params: {
          seed: {
            seconds: 2,
            sequenceLength: 4,
            waveVoices: Array.from({ length: 200 }, () => voice),
          },
        },
      },
    ]),
    { site: SITE },
  );
  assert.match(messages(report.errors), /gen\.seed/);
});

void test('SPEC-SHARING-MCP R5: a sample ref must be a whole Freesound reference on its CDN', async () => {
  const sample = (id: string, track: string) => ({
    id,
    type: 'source.sample',
    x: id === 'a' ? 3 : -3,
    y: 0,
    params: { track },
  });
  const report = await validatePatch(
    engine,
    patchOf([...powered, sample('a', 'freesound:1'), sample('b', 'freesound:2')], {
      refs: {
        'freesound:1': {
          provider: 'freesound',
          id: 1,
          name: 'one',
          username: 'someone',
          preview: 'https://elsewhere.example/one.mp3',
        },
        'freesound:2': { provider: 'freesound', id: '../x' },
      },
    }),
    { site: SITE },
  );
  const text = messages(report.errors);
  assert.match(text, /a: .*Freesound's CDN/);
  assert.match(text, /b: .*id, name and username/);
});

void test('SPEC-SHARING-MCP R5: a SampleGen recipe missing what the generator reads is an error', async () => {
  const voice = {
    VoiceType: 0,
    WaveType: 0,
    Frequency: 220,
    Value: 0,
    Volume: 1,
    Polarity: 1,
    Drift: 1,
    FDest: 220,
    Slide: false,
    Sequence: [],
  };
  const whole = { gain: 1, noise: 0, amp: 1, glide: 1, octaving: 0, voices: 1, harmonics: 0 };
  const recipe = (seed: Record<string, unknown>) =>
    validatePatch(
      engine,
      patchOf([...powered, { id: 'gen', type: 'source.sample-gen', x: 3, y: 0, params: { seed } }]),
      { site: SITE },
    );
  const base = { seconds: 2, sequenceLength: 4 };
  const made = await recipe({ ...base, ...whole, waveVoices: [voice] });
  assert.doesNotMatch(messages(made.errors), /gen\.seed/);
  const bare = await recipe({ ...base, waveVoices: [{ Sequence: [] }] });
  assert.match(messages(bare.errors), /gen\.seed/);
  const noGain = await recipe({ ...base, ...whole, gain: undefined, waveVoices: [voice] });
  assert.match(messages(noGain.errors), /gen\.seed/);
  const badVoice = await recipe({ ...base, ...whole, waveVoices: [{ ...voice, Volume: 'x' }] });
  assert.match(messages(badVoice.errors), /gen\.seed/);
});

void test('SPEC-SHARING-MCP R5: an Envelope attack shorter than its slider goes is in range', async () => {
  const report = await validatePatch(
    engine,
    patchOf([
      ...powered,
      { id: 'env', type: 'fx.envelope', x: 3, y: 0, params: { attack: 0.005 } },
    ]),
    { site: SITE },
  );
  assert.doesNotMatch(messages(report.errors), /attack/);
});

void test('SPEC-SHARING-MCP R5: self-power is for engine tests; Lasers and Emitters need power', async () => {
  for (const value of [true, 1]) {
    const report = await validatePatch(
      engine,
      patchOf([
        { id: 'laser', type: 'power.laser', x: 0, y: 0, params: { selfPoweredMode: value } },
        { id: 'emitter', type: 'power.emitter', x: 20, y: 0, params: { selfPoweredMode: value } },
      ]),
      { site: SITE },
    );
    const text = messages(report.errors);
    assert.match(text, /laser: selfPoweredMode/, String(value));
    assert.match(text, /emitter: selfPoweredMode/, String(value));
    assert.equal(report.link, undefined);
  }
});
