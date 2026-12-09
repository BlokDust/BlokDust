import assert from 'node:assert/strict';
import { test } from 'node:test';

import { runPatch } from '../src/engine.ts';
import { engineModule } from './engineModule.ts';

const engine = engineModule();

void test('SPEC-SHARING-MCP R5a: the last blocks of a patch longer than the command queue connect', () => {
  const eqParams = Object.fromEntries(
    [1, 2, 3, 4].flatMap((band) => [
      [`frequency_${band}`, 200 * band],
      [`Q_${band}`, 2],
      [`gain_${band}`, 3],
    ]),
  );
  for (const count of [160, 170, 180, 240]) {
    const blocks = [
      ...Array.from({ length: count }, (_, index) => ({
        id: `eq${index}`,
        type: 'fx.eq',
        x: (index % 20) * 20,
        y: 100 + Math.floor(index / 20) * 20,
        params: eqParams,
      })),
      { id: 'lfo', type: 'fx.lfo', x: 0, y: 0 },
      { id: 'lfo2', type: 'fx.lfo', x: 2, y: 0 },
    ];
    const run = runPatch(engine, { blocks }, 0);
    assert.ok(
      run.connections.some((pair) => [...pair].sort().join() === 'lfo,lfo2'),
      `${count} EQs: the LFOs added last did not connect`,
    );
  }
});
