import assert from 'node:assert/strict';
import { test } from 'node:test';

import { findBlocks } from '../src/catalogue.ts';
import { CATALOGUE } from '../src/generated/catalogue.gen.ts';

void test('SPEC-SHARING-MCP R4 S2: one call finds every block with a frequency param', () => {
  const found = findBlocks({ param: 'frequency' });
  const expected = CATALOGUE.filter((block) =>
    block.params.some((param) => /frequency/i.test(`${param.key} ${param.label ?? ''}`)),
  ).map((block) => block.id);
  assert.ok(expected.length > 1);
  for (const id of expected)
    assert.ok(
      found.blocks.some((block) => block.id === id),
      id,
    );
});

void test('SPEC-SHARING-MCP R4: filters combine', () => {
  const found = findBlocks({ kind: 'post-effect', text: 'reverb' });
  assert.deepEqual(
    found.blocks.map((block) => block.id),
    ['fx.convolver', 'fx.reverb'],
  );
});

void test('SPEC-SHARING-MCP R4: ids return those blocks in full detail', () => {
  const found = findBlocks({ ids: ['source.tone', 'fx.filter'], detail: 'full' });
  assert.deepEqual(
    found.blocks.map((block) => block.id),
    ['source.tone', 'fx.filter'],
  );
  for (const block of found.blocks) assert.ok('params' in block && block.params.length > 0);
});

void test('SPEC-SHARING-MCP R4: summaries name params without their detail', () => {
  const found = findBlocks({ category: 'power' });
  assert.ok(found.blocks.length > 5);
  for (const block of found.blocks) {
    assert.ok(!('params' in block));
    assert.ok(Array.isArray(block.paramKeys));
  }
});

void test('SPEC-SHARING-MCP R4: unknown ids are reported, not dropped silently', () => {
  const found = findBlocks({ ids: ['fx.reverb', 'fx.nope'] });
  assert.deepEqual(found.unknownIds, ['fx.nope']);
});
