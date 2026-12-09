import assert from 'node:assert/strict';
import { test } from 'node:test';

import { layoutPatch, type LayoutRequest } from '../src/layout.ts';
import { validatePatch } from '../src/validate.ts';
import { engineModule } from './engineModule.ts';

const engine = engineModule();
const SITE = 'https://blokdust.example';
const pairKey = ([a, b]: [string, string]) => [a, b].sort().join(' ');
function sameGraph(got: [string, string][], want: [string, string][]) {
  assert.deepEqual(got.map(pairKey).sort(), want.map(pairKey).sort());
}

async function engineConnections(request: LayoutRequest) {
  const result = await layoutPatch(engine, request, { site: SITE });
  const report = await validatePatch(engine, result.patch, { site: SITE });
  assert.deepEqual(report.errors, []);
  return {
    result,
    report,
    made: report.connections.map((pair): [string, string] => [pair.a, pair.b]),
  };
}

void test('SPEC-SHARING-MCP R6 S3: power, emitter, tone and reverb connect exactly as asked', async () => {
  const connections: [string, string][] = [
    ['power', 'emitter'],
    ['power', 'tone'],
    ['tone', 'reverb'],
  ];
  const { result, made } = await engineConnections({
    blocks: [
      { id: 'emitter', type: 'power.emitter' },
      { id: 'power', type: 'power.power' },
      { id: 'tone', type: 'source.tone' },
      { id: 'reverb', type: 'fx.reverb' },
    ],
    connections,
  });
  sameGraph(made, connections);
  assert.deepEqual(result.couldNotMake, []);
});

void test('SPEC-SHARING-MCP R6: separate chains stay apart and effects keep the order asked', async () => {
  const connections: [string, string][] = [
    ['power', 'lead'],
    ['lead', 'delay'],
    ['lead', 'crusher'],
    ['lead', 'reverb'],
    ['power', 'bass'],
    ['bass', 'filter'],
  ];
  const { result, made } = await engineConnections({
    blocks: [
      { id: 'power', type: 'power.power' },
      { id: 'lead', type: 'source.tone', params: { transpose: 12 } },
      { id: 'delay', type: 'fx.stereo-delay' },
      { id: 'crusher', type: 'fx.bit-crusher' },
      { id: 'reverb', type: 'fx.reverb' },
      { id: 'bass', type: 'source.tone', params: { transpose: -12 } },
      { id: 'filter', type: 'fx.filter', params: { frequency: 300 } },
    ],
    connections,
  });
  sameGraph(made, connections);
  assert.deepEqual(result.patch.connectionOrder, connections);
  assert.equal(result.patch.blocks.find((block) => block.id === 'lead')?.params?.transpose, 12);
});

void test('SPEC-SHARING-MCP R6: blocks never overlap', async () => {
  const { result } = await engineConnections({
    blocks: [
      { id: 'power', type: 'power.power' },
      { id: 'a', type: 'source.tone' },
      { id: 'b', type: 'source.noise' },
      { id: 'c', type: 'source.tone' },
      { id: 'fx', type: 'fx.reverb' },
    ],
    connections: [
      ['power', 'a'],
      ['power', 'b'],
      ['power', 'c'],
      ['a', 'fx'],
      ['b', 'fx'],
      ['c', 'fx'],
    ],
  });
  const blocks = result.patch.blocks;
  for (const [index, block] of blocks.entries())
    for (const other of blocks.slice(index + 1))
      assert.ok(Math.hypot(block.x - other.x, block.y - other.y) >= 3, `${block.id} ${other.id}`);
});

void test('SPEC-SHARING-MCP R6: a pair that cannot connect is reported, the rest still made', async () => {
  const { result, made } = await engineConnections({
    blocks: [
      { id: 'emitter', type: 'power.emitter' },
      { id: 'reverb', type: 'fx.reverb' },
      { id: 'power', type: 'power.power' },
      { id: 'tone', type: 'source.tone' },
    ],
    connections: [
      ['emitter', 'reverb'],
      ['power', 'tone'],
    ],
  });
  sameGraph(made, [['power', 'tone']]);
  assert.equal(result.couldNotMake.length, 1);
  assert.match(result.couldNotMake[0].reason ?? '', /never connect/);
  assert.deepEqual(result.patch.connectionOrder, [['power', 'tone']]);
});

void test('SPEC-SHARING-MCP R6: an emitter aimed at a block hits it', async () => {
  const { report, result } = await engineConnections({
    blocks: [
      { id: 'power', type: 'power.power' },
      { id: 'emitter', type: 'power.emitter', params: { rate: 30 } },
      { id: 'tone', type: 'source.tone' },
      { id: 'reverb', type: 'fx.reverb' },
    ],
    connections: [
      ['power', 'emitter'],
      ['tone', 'reverb'],
    ],
    hits: [['emitter', 'tone']],
  });
  assert.deepEqual(report.warnings, []);
  assert.deepEqual(result.couldNotHit, []);
});

void test('SPEC-SHARING-MCP R6: the same request gives the same layout', async () => {
  const request: LayoutRequest = {
    blocks: [
      { id: 'power', type: 'power.power' },
      { id: 'tone', type: 'source.tone' },
      { id: 'filter', type: 'fx.filter' },
    ],
    connections: [
      ['power', 'tone'],
      ['tone', 'filter'],
    ],
  };
  const first = await layoutPatch(engine, request, { site: SITE });
  const second = await layoutPatch(engine, request, { site: SITE });
  assert.deepEqual(first.patch, second.patch);
  assert.ok(first.link?.startsWith(`${SITE}/?c=p`));
});

void test('SPEC-SHARING-MCP R6: a hit from an emitter that never fires is reported even when the target has power', async () => {
  const result = await layoutPatch(
    engine,
    {
      blocks: [
        { id: 'emitter', type: 'power.emitter' },
        { id: 'power', type: 'power.power' },
        { id: 'tone', type: 'source.tone' },
      ],
      connections: [['power', 'tone']],
      hits: [['emitter', 'tone']],
    },
    { site: SITE },
  );
  assert.deepEqual(
    result.couldNotHit.map((miss) => [miss.from, miss.to]),
    [['emitter', 'tone']],
  );
});

void test('SPEC-SHARING-MCP R6: a layout request over the patch size limit is refused', async () => {
  await assert.rejects(
    layoutPatch(
      engine,
      {
        blocks: [{ id: 'tone', type: 'source.tone' }],
        connections: [],
        title: 'x'.repeat(70 * 1024),
      },
      { site: SITE },
    ),
    /over the \d+ KiB limit/,
  );
});

void test('SPEC-SHARING-MCP R6: a layout request with more blocks than the engine holds is refused', async () => {
  await assert.rejects(
    layoutPatch(
      engine,
      {
        blocks: Array.from({ length: 513 }, (_, index) => ({
          id: `t${index}`,
          type: 'source.tone',
        })),
        connections: [],
      },
      { site: SITE },
    ),
    /more than \d+ blocks/,
  );
});

void test('SPEC-SHARING-MCP R6: an emitter asked to hit two blocks reports the one it is not aimed at', async () => {
  const { result } = await engineConnections({
    blocks: [
      { id: 'power', type: 'power.power' },
      { id: 'emitter', type: 'power.emitter', params: { rate: 30 } },
      { id: 'tone', type: 'source.tone' },
      { id: 'tone2', type: 'source.tone' },
      { id: 'power2', type: 'power.power' },
    ],
    connections: [
      ['power', 'emitter'],
      ['power2', 'tone'],
      ['power2', 'tone2'],
    ],
    hits: [
      ['emitter', 'tone'],
      ['emitter', 'tone2'],
    ],
  });
  assert.deepEqual(
    result.couldNotHit.map((hit) => [hit.from, hit.to]),
    [['emitter', 'tone']],
  );
});
