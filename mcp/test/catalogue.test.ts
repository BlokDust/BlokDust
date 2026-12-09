import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';

import { CATALOGUE } from '../src/generated/catalogue.gen.ts';

const manifests = ['source', 'effect', 'power', 'interaction'].flatMap((category) =>
  readdirSync(new URL(`../../blocks/${category}`, import.meta.url)).map(
    (file) =>
      JSON.parse(
        readFileSync(new URL(`../../blocks/${category}/${file}`, import.meta.url), 'utf8'),
      ) as {
        id: string;
        mcp?: boolean;
        connection: { catchment: number } | null;
        params: { key: string; internal?: boolean }[];
      },
  ),
);

const served = manifests.filter((manifest) => manifest.mcp !== false);

void test('SPEC-SHARING-MCP R2: every block in the manifests is in the catalogue, catchment and all', () => {
  assert.equal(CATALOGUE.length, served.length);
  for (const manifest of served) {
    const block = CATALOGUE.find((entry) => entry.id === manifest.id);
    assert.ok(block, manifest.id);
    assert.equal(block.catchment, manifest.connection?.catchment ?? 0, manifest.id);
  }
});

void test('SPEC-SHARING-MCP R3a: the catalogue has no Stage blocks', () => {
  for (const id of ['source.stage', 'input.stage-in'])
    assert.ok(!CATALOGUE.some((block) => block.id === id), id);
});

void test('SPEC-SHARING-MCP R2: every param a patch can set has a plain-English description', () => {
  for (const block of CATALOGUE)
    for (const param of block.params)
      assert.ok(param.description.length >= 15, `${block.id}.${param.key} needs a description`);
});

void test('SPEC-SHARING-MCP R2: params patches never set are left out', () => {
  const lfo = CATALOGUE.find((block) => block.id === 'fx.lfo');
  assert.ok(lfo);
  assert.ok(lfo.params.some((param) => param.key === 'target'));
  assert.ok(!lfo.params.some((param) => param.key === 'targetBlock'));
});

void test('SPEC-SHARING-MCP R2: slider ranges are in the real units patches store', () => {
  const filter = CATALOGUE.find((block) => block.id === 'fx.filter');
  const frequency = filter?.params.find((param) => param.key === 'frequency');
  assert.deepEqual([frequency?.min, frequency?.max], [20, 20000]);
});
