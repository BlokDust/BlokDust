// Place blocks so the engine makes exactly the connections asked for.
import { blockById } from './catalogue.ts';
import { Sandbox, typesConnect } from './engine.ts';
import { ENGINE_MAX_BLOCKS, oversize, validatePatch, type Issue, type Pair } from './validate.ts';

const MIN_SPACING = 3;
const SEARCH_RADIUS = 12;
const GROUP_GAP = 10;
const HIT_DISTANCE: [number, number] = [5, 12];
const PATH_CLEARANCE = 2;
const PARKED = 100000;
const V1_UNITS_PER_CELL = 15;
/** How far a label sits from the block it is beside, in cells; text runs right from its dot. */
const LABEL_GAP = 3;
const LABEL_CELLS_PER_CHAR = 0.4;
/** Lines of a label are this many cells apart. */
const LABEL_LINE_CELLS = 1.12;

const labelLines = (text: string) => text.split('\n');
const labelWidth = (text: string) =>
  Math.max(...labelLines(text).map((line) => line.length)) * LABEL_CELLS_PER_CHAR;
export const MAX_LABEL_LENGTH = 200;

export interface LayoutBlock {
  id: string;
  type: string;
  params?: Record<string, unknown>;
}
export interface LayoutRequest {
  blocks: LayoutBlock[];
  connections: [string, string][];
  /** [emitter or laser, target]: aim it so its particles or beam hit the target. */
  hits?: [string, string][];
  tempo?: number;
  title?: string;
  seed?: number;
  /** Words on the stage beside a block. */
  labels?: LabelRequest[];
}
export type LabelSide = 'above' | 'below' | 'left' | 'right';
export interface LabelRequest {
  text: string;
  near: string;
  side?: LabelSide;
}
export interface PatchLabel {
  id: string;
  text: string;
  x: number;
  y: number;
}
export interface PlacedPatchBlock extends LayoutBlock {
  x: number;
  y: number;
}
export interface LaidOutPatch {
  format: 'blokdust.patch';
  version: 2;
  seed: number;
  tempo?: number;
  blocks: PlacedPatchBlock[];
  connectionOrder: [string, string][];
  labels?: PatchLabel[];
  meta?: { title: string };
}
export interface LayoutResult {
  patch: LaidOutPatch;
  connections: Pair[];
  couldNotMake: Pair[];
  unexpected: Pair[];
  couldNotHit: { from: string; to: string; reason: string }[];
  errors: Issue[];
  warnings: Issue[];
  link?: string;
}

interface Point {
  x: number;
  y: number;
}

const distance = (a: Point, b: Point) => Math.hypot(a.x - b.x, a.y - b.y);

function segmentDistance(point: Point, from: Point, to: Point): number {
  const length = distance(from, to) ** 2;
  if (length === 0) return distance(point, from);
  const along = Math.max(
    0,
    Math.min(
      1,
      ((point.x - from.x) * (to.x - from.x) + (point.y - from.y) * (to.y - from.y)) / length,
    ),
  );
  return distance(point, {
    x: from.x + along * (to.x - from.x),
    y: from.y + along * (to.y - from.y),
  });
}

/** Integer points around a centre, nearest first, in a fixed order. */
function spiral(centre: Point, radius: number): Point[] {
  const points: Point[] = [];
  for (let dy = -radius; dy <= radius; dy++)
    for (let dx = -radius; dx <= radius; dx++)
      if (Math.hypot(dx, dy) <= radius) points.push({ x: centre.x + dx, y: centre.y + dy });
  return points.sort(
    (a, b) =>
      distance(a, centre) - distance(b, centre) ||
      Math.atan2(a.y - centre.y, a.x - centre.x) - Math.atan2(b.y - centre.y, b.x - centre.x),
  );
}

function checkRequest(request: LayoutRequest): void {
  const tooBig = oversize('the request', request);
  if (tooBig) throw new Error(tooBig);
  if (request.blocks.length > ENGINE_MAX_BLOCKS)
    throw new Error(
      `${request.blocks.length} blocks: more than ${ENGINE_MAX_BLOCKS} blocks is more than the engine holds`,
    );
  const ids = new Set<string>();
  for (const block of request.blocks) {
    if (!blockById(block.type)) throw new Error(`${block.id}: unknown block type "${block.type}"`);
    if (ids.has(block.id)) throw new Error(`duplicate block id "${block.id}"`);
    ids.add(block.id);
  }
  for (const [a, b] of [...request.connections, ...(request.hits ?? [])])
    for (const id of [a, b]) if (!ids.has(id)) throw new Error(`"${id}" is not one of the blocks`);
  for (const label of request.labels ?? []) {
    if (!ids.has(label.near))
      throw new Error(`label "${label.text}": "${label.near}" is not one of the blocks`);
    if (!label.text.trim() || label.text.length > MAX_LABEL_LENGTH)
      throw new Error(`label text must be 1 to ${MAX_LABEL_LENGTH} characters`);
  }
}

const SIDES: LabelSide[] = ['below', 'above', 'right', 'left'];
/** Blocks are about this far across from their centre. */
const BLOCK_RADIUS = 2.2;
/** As close as a label's text may come to a block when there is no room further out. */
const TIGHT_RADIUS = 1.8;

function labelAt(text: string, block: Point, side: LabelSide): Point {
  const width = labelWidth(text);
  const at =
    side === 'above'
      ? {
          x: block.x - 1,
          y: block.y - LABEL_GAP - (labelLines(text).length - 1) * LABEL_LINE_CELLS,
        }
      : side === 'left'
        ? { x: block.x - LABEL_GAP - width, y: block.y }
        : side === 'right'
          ? { x: block.x + LABEL_GAP, y: block.y }
          : { x: block.x - 1, y: block.y + LABEL_GAP };
  return { x: Math.round(at.x * 2) / 2, y: at.y };
}

/** Whether a label's lines of text, from its dot rightwards, keep clear of every block. */
function clear(text: string, at: Point, blocks: Point[], radius = BLOCK_RADIUS): boolean {
  return labelLines(text).every((line, index) => {
    const y = at.y + index * LABEL_LINE_CELLS,
      end = at.x + line.length * LABEL_CELLS_PER_CHAR;
    return blocks.every((block) => segmentDistance(block, { x: at.x, y }, { x: end, y }) >= radius);
  });
}

const NUDGES = [0, 0.5, -0.5, 1, -1, 1.5, -1.5, 2, -2, 3, -3];
/** A label's dot is at most this far from its block, and this much nearer it than any other. */
const LABEL_REACH = 5;
const LABEL_MARGIN = 1.5;
/** Every half-cell spot near a block, nearest first. */
const RING = Array.from({ length: 33 * 33 }, (_, index) => ({
  x: (index % 33) / 2 - 8,
  y: Math.floor(index / 33) / 2 - 8,
}))
  .filter((offset) => Math.hypot(offset.x, offset.y) >= BLOCK_RADIUS)
  .sort((one, two) => Math.hypot(one.x, one.y) - Math.hypot(two.x, two.y));

/** The label's spot moved along its side of the block. */
function nudged(at: Point, side: LabelSide, by: number): Point {
  return side === 'above' || side === 'below'
    ? { x: at.x + by, y: at.y }
    : { x: at.x, y: at.y + by };
}

interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}
function labelBox(text: string, at: Point): Box {
  return {
    left: at.x - 1,
    top: at.y - 1,
    right: at.x + labelWidth(text) + 0.5,
    bottom: at.y + (labelLines(text).length - 1) * LABEL_LINE_CELLS + 1,
  };
}
const overlap = (one: Box, two: Box) =>
  one.left < two.right && two.left < one.right && one.top < two.bottom && two.top < one.bottom;

/** Labels clear of blocks and each other, each dot nearest its own block: people read a label as
 * about the block by its dot. */
export function placeLabels(
  requests: LabelRequest[],
  blocks: (Point & { id: string })[],
): PatchLabel[] {
  const placed: PatchLabel[] = [];
  requests.forEach((label, index) => {
    const block = blocks.find((other) => other.id === label.near) ?? { x: 0, y: 0 };
    const sides = [label.side ?? 'below', ...SIDES.filter((side) => side !== label.side)];
    const fits = (at: Point, loose = 0, radius = BLOCK_RADIUS) =>
      distance(at, block) <=
        LABEL_REACH + loose * 2 + (labelLines(label.text).length - 1) * LABEL_LINE_CELLS &&
      clear(label.text, at, blocks, radius) &&
      blocks.every(
        (other) =>
          other === block || distance(at, other) >= distance(at, block) + LABEL_MARGIN - loose,
      ) &&
      placed.every((before) => !overlap(labelBox(label.text, at), labelBox(before.text, before)));
    const beside = sides.flatMap((side) =>
      NUDGES.map((by) => nudged(labelAt(label.text, block, side), side, by)),
    );
    const around = RING.map((offset) => ({ x: block.x + offset.x, y: block.y + offset.y }));
    const candidates = [...beside, ...around];
    const at =
      candidates.find((spot) => fits(spot)) ??
      candidates.find((spot) => fits(spot, 1)) ??
      candidates.find((spot) => fits(spot, LABEL_MARGIN)) ??
      candidates.find((spot) => fits(spot, LABEL_MARGIN, TIGHT_RADIUS)) ??
      candidates.find(
        (spot) =>
          clear(label.text, spot, blocks) &&
          placed.every(
            (before) => !overlap(labelBox(label.text, spot), labelBox(before.text, before)),
          ),
      ) ??
      labelAt(label.text, block, sides[0]);
    placed.push({ id: `l${index + 1}`, text: label.text, x: at.x, y: at.y });
  });
  return placed;
}

/** Breadth first from the most connected block, so each block meets a placed neighbour. */
function placementOrder(request: LayoutRequest, near: Map<string, string[]>): string[] {
  const order: string[] = [];
  const seen = new Set<string>();
  const byDegree = [...request.blocks].sort(
    (a, b) => (near.get(b.id)?.length ?? 0) - (near.get(a.id)?.length ?? 0),
  );
  for (const start of byDegree) {
    if (seen.has(start.id)) continue;
    const queue = [start.id];
    seen.add(start.id);
    while (queue.length) {
      const id = queue.shift() ?? '';
      order.push(id);
      for (const next of near.get(id) ?? [])
        if (!seen.has(next)) {
          seen.add(next);
          queue.push(next);
        }
    }
  }
  return order;
}

interface Placement {
  module: WebAssembly.Module;
  sandbox: Sandbox;
  placed: Map<string, Point>;
  types: Map<string, string>;
  wanted: Map<string, Set<string>>;
  hits: [string, string][];
}

function reach(state: Placement, a: string, b: string): number {
  const catchment = (id: string) => blockById(state.types.get(id) ?? '')?.catchment ?? 0;
  return Math.max(catchment(a), catchment(b));
}

function blocksPath(state: Placement, id: string, at: Point): boolean {
  return state.hits.some(([from, to]) => {
    const start = from === id ? at : state.placed.get(from);
    const end = to === id ? at : state.placed.get(to);
    if (!start || !end) return false;
    if (from === id || to === id)
      return [...state.placed].some(
        ([other, point]) =>
          other !== from && other !== to && segmentDistance(point, start, end) < PATH_CLEARANCE,
      );
    return segmentDistance(at, start, end) < PATH_CLEARANCE;
  });
}

function fits(state: Placement, id: string, at: Point): boolean {
  for (const [other, point] of state.placed) {
    const apart = distance(at, point);
    if (apart < MIN_SPACING) return false;
    if (state.wanted.get(id)?.has(other) && apart > reach(state, id, other)) return false;
  }
  return state.hits.every(([from, to]) => {
    const partner = from === id ? to : to === id ? from : null;
    const point = partner ? state.placed.get(partner) : undefined;
    if (!point) return true;
    const apart = distance(at, point);
    return apart >= HIT_DISTANCE[0] && apart <= HIT_DISTANCE[1];
  });
}

function anchorFor(state: Placement, id: string): Point {
  const partners = [
    ...(state.wanted.get(id) ?? []),
    ...state.hits.flatMap(([from, to]) => (from === id ? [to] : to === id ? [from] : [])),
  ]
    .map((other) => state.placed.get(other))
    .filter((point) => point !== undefined);
  if (partners.length)
    return {
      x: Math.round(partners.reduce((sum, point) => sum + point.x, 0) / partners.length),
      y: Math.round(partners.reduce((sum, point) => sum + point.y, 0) / partners.length),
    };
  if (!state.placed.size) return { x: 0, y: 0 };
  return { x: Math.max(...[...state.placed.values()].map((point) => point.x)) + GROUP_GAP, y: 0 };
}

function place(state: Placement, id: string): void {
  const type = state.types.get(id) ?? '';
  state.sandbox.add(id, type, PARKED, PARKED);
  const wantedPlaced = [...(state.wanted.get(id) ?? [])].filter((other) => state.placed.has(other));
  let best: { at: Point; score: number } | null = null;
  const candidates = spiral(anchorFor(state, id), SEARCH_RADIUS);
  for (const at of candidates.filter((point) => fits(state, id, point))) {
    state.sandbox.move(id, at.x, at.y);
    const got = state.sandbox.neighbours(id);
    const good = wantedPlaced.filter((other) => got.has(other)).length;
    const bad = got.size - good;
    const score =
      bad * 100 + (wantedPlaced.length - good) * 10 + (blocksPath(state, id, at) ? 1 : 0);
    if (!best || score < best.score) best = { at, score };
    if (score === 0) break;
  }
  const at =
    best?.at ??
    candidates.find((point) =>
      [...state.placed.values()].every((other) => distance(point, other) >= MIN_SPACING),
    ) ??
    anchorFor(state, id);
  state.sandbox.move(id, at.x, at.y);
  state.placed.set(id, at);
}

function aim(block: PlacedPatchBlock, target: Point): PlacedPatchBlock {
  const dx = target.x - block.x;
  const dy = target.y - block.y;
  const maxRange =
    blockById(block.type)?.params.find((param) => param.key === 'range')?.max ?? 2000;
  const range = Math.min(maxRange, Math.round((Math.hypot(dx, dy) + 1) * V1_UNITS_PER_CELL));
  return {
    ...block,
    params: { ...block.params, angle: Math.round((Math.atan2(dy, dx) * 180) / Math.PI), range },
  };
}

function laidOut(request: LayoutRequest, placed: Map<string, Point>): LaidOutPatch {
  const points = [...placed.values()];
  const centre = {
    x: Math.round(
      (Math.min(...points.map((point) => point.x)) + Math.max(...points.map((point) => point.x))) /
        2,
    ),
    y: Math.round(
      (Math.min(...points.map((point) => point.y)) + Math.max(...points.map((point) => point.y))) /
        2,
    ),
  };
  let blocks = request.blocks.map((block): PlacedPatchBlock => {
    const point = placed.get(block.id) ?? { x: 0, y: 0 };
    return { ...block, params: { ...block.params }, x: point.x - centre.x, y: point.y - centre.y };
  });
  for (const [from, to] of request.hits ?? []) {
    const target = blocks.find((block) => block.id === to);
    if (target) blocks = blocks.map((block) => (block.id === from ? aim(block, target) : block));
  }
  const labels = placeLabels(request.labels ?? [], blocks);
  return {
    format: 'blokdust.patch',
    version: 2,
    seed: request.seed ?? 1,
    ...(request.tempo !== undefined ? { tempo: request.tempo } : {}),
    blocks,
    connectionOrder: request.connections,
    ...(labels.length ? { labels } : {}),
    ...(request.title ? { meta: { title: request.title } } : {}),
  };
}

export async function layoutPatch(
  module: WebAssembly.Module,
  request: LayoutRequest,
  options: { site: string },
): Promise<LayoutResult> {
  checkRequest(request);
  const types = new Map(request.blocks.map((block) => [block.id, block.type]));
  const wanted = new Map<string, Set<string>>();
  for (const [a, b] of request.connections) {
    if (!typesConnect(module, types.get(a) ?? '', types.get(b) ?? '')) continue;
    wanted.set(a, (wanted.get(a) ?? new Set()).add(b));
    wanted.set(b, (wanted.get(b) ?? new Set()).add(a));
  }
  const hits = request.hits ?? [];
  const near = new Map<string, string[]>();
  for (const [a, b] of [...request.connections, ...hits]) {
    near.set(a, [...(near.get(a) ?? []), b]);
    near.set(b, [...(near.get(b) ?? []), a]);
  }
  const sandbox = new Sandbox(module);
  const state: Placement = { module, sandbox, placed: new Map(), types, wanted, hits };
  try {
    for (const id of placementOrder(request, near)) place(state, id);
  } finally {
    sandbox.dispose();
  }
  const check = (patch: LaidOutPatch) =>
    validatePatch(module, patch, { site: options.site, intended: request.connections });
  let patch = laidOut(request, state.placed);
  let report = await check(patch);
  const pairKey = (a: string, b: string) => [a, b].sort().join('\u0000');
  const made = new Set(report.connections.map((pair) => pairKey(pair.a, pair.b)));
  const connectionOrder = request.connections.filter(([a, b]) => made.has(pairKey(a, b)));
  if (connectionOrder.length < request.connections.length) {
    patch = { ...patch, connectionOrder };
    report = await check(patch);
  }
  const powered = new Set(report.powered);
  const firing = new Set(report.firing);
  const aims = new Map(hits);
  return {
    patch,
    connections: report.connections,
    couldNotMake: report.missing,
    unexpected: report.unexpected,
    couldNotHit: hits.flatMap(([from, to]) => {
      const aimedAt = aims.get(from);
      if (aimedAt !== to)
        return [{ from, to, reason: `${from} aims at one block, and is aimed at ${aimedAt}` }];
      const kind = blockById(types.get(to) ?? '')?.kind;
      if (kind !== 'audio-source' && kind !== 'power-source') return [];
      if (firing.has(from) && powered.has(to)) return [];
      return [
        {
          from,
          to,
          reason: `${to} never got power from ${from}: is ${from} powered (a Power, Toggle or Pulse within reach), and is its path clear?`,
        },
      ];
    }),
    errors: report.errors,
    warnings: report.warnings,
    ...(report.link ? { link: report.link } : {}),
  };
}
