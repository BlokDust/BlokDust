import assert from 'node:assert/strict';
import { test } from 'node:test';

import { guideMarkdown } from '../src/guide.ts';
import { layoutPatch, placeLabels } from '../src/layout.ts';
import { validatePatch } from '../src/validate.ts';
import { engineModule } from './engineModule.ts';

const engine = engineModule();
const SITE = 'https://blokdust.example';
const tone = { id: 'tone', type: 'source.tone', x: 0, y: 0 };

void test('SPEC-SHARING-MCP R3: the guide explains labels in the patch format', () => {
  const guide = guideMarkdown(engine);
  assert.match(guide, /"labels": \[/);
  assert.match(guide, /`labels` are words on the stage/);
});

void test('SPEC-SHARING-MCP R6: layout_patch puts each label beside its block, clear of it', async () => {
  const result = await layoutPatch(
    engine,
    {
      blocks: [
        { id: 'power', type: 'power.power' },
        { id: 'tone', type: 'source.tone' },
      ],
      connections: [['power', 'tone']],
      labels: [
        { text: 'A drone', near: 'tone' },
        { text: 'Always on', near: 'power', side: 'right' },
      ],
    },
    { site: SITE },
  );
  const at = (id: string) => result.patch.blocks.find((block) => block.id === id);
  const [drone, always] = result.patch.labels ?? [];
  assert.equal(drone.text, 'A drone');
  const tonePoint = at('tone') ?? { x: 0, y: 0 };
  assert.ok(Math.hypot(drone.x - tonePoint.x, drone.y - tonePoint.y) <= 4, 'beside its block');
  assert.equal(always.x, (at('power')?.x ?? 0) + 3);
  assert.deepEqual(result.warnings, []);
  assert.deepEqual(result.errors, []);
});

void test('SPEC-SHARING-MCP R6: a label beside a block that is not there is refused', async () => {
  await assert.rejects(
    layoutPatch(
      engine,
      {
        blocks: [{ id: 'tone', type: 'source.tone' }],
        connections: [],
        labels: [{ text: 'x', near: 'nope' }],
      },
      { site: SITE },
    ),
    /"nope" is not one of the blocks/,
  );
});

void test('SPEC-SHARING-MCP R5: validate_patch checks labels and warns when one sits on a block', async () => {
  const base = { format: 'blokdust.patch', version: 2, blocks: [tone] };
  const bad = await validatePatch(
    engine,
    {
      ...base,
      labels: [
        { id: 'l1', text: 'x'.repeat(201), x: 9, y: 9 },
        { id: 'l2', x: 1 },
      ],
    },
    { site: SITE },
  );
  assert.deepEqual(
    bad.errors.map((issue) => issue.field),
    ['labels[0]', 'labels[1]'],
  );
  const over = await validatePatch(
    engine,
    { ...base, labels: [{ id: 'l1', text: 'on top', x: 0.5, y: 0 }] },
    { site: SITE },
  );
  assert.match(over.warnings.map((issue) => issue.message).join(), /sits on tone/);
});

void test('SPEC-SHARING-MCP R6: a label of several lines above its block ends clear of it', async () => {
  const result = await layoutPatch(
    engine,
    {
      blocks: [{ id: 'tone', type: 'source.tone' }],
      connections: [],
      labels: [{ text: 'One\nTwo\nThree', near: 'tone', side: 'above' }],
    },
    { site: SITE },
  );
  const tonePoint = result.patch.blocks[0];
  const [label] = result.patch.labels ?? [];
  const lastLine = label.y + 2 * 1.12;
  assert.ok(tonePoint.y - lastLine >= 2, `last line at ${lastLine}, block at ${tonePoint.y}`);
});

void test('SPEC-SHARING-MCP R6: each label dot is nearer its own block than any other', () => {
  const blocks = [
    { id: 'power', x: -18, y: 4 },
    { id: 'hats', x: -14, y: 1 },
    { id: 'beat', x: -14, y: 7 },
    { id: 'bar', x: -18, y: 8 },
  ];
  const labels = placeLabels(
    [
      { text: 'This one hits the kick\non every beat', near: 'beat', side: 'left' },
      { text: 'Once a bar', near: 'bar' },
      { text: 'Four times a beat', near: 'hats', side: 'above' },
    ],
    blocks,
  );
  for (const [index, near] of ['beat', 'bar', 'hats'].entries()) {
    const label = labels[index];
    const nearest = [...blocks].sort(
      (one, two) =>
        Math.hypot(one.x - label.x, one.y - label.y) - Math.hypot(two.x - label.x, two.y - label.y),
    )[0];
    assert.equal(nearest.id, near, `label ${index + 1} at ${label.x},${label.y}`);
  }
});
