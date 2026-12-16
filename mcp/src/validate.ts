// What is wrong with a patch, what the engine made of it, and its link.
import type { Patch } from '../../web/src/patch/loadPatch.ts';
import { blockById, type CatalogueBlock } from './catalogue.ts';
import { runPatch, typesConnect } from './engine.ts';
import { MAX_PATCH_BYTES } from '../../shared/patchToken.ts';
import { usableRecipe } from '../../web/src/patch/sampleGenRecipe.ts';
import { onFreesoundCdn, readRef } from '../../web/src/patch/sampleRefs.ts';
import { shareLink } from './links.ts';

/** Long enough for a slow emitter's first particles to land. */
const RUN_SECONDS = 6;
const CONTROLLER_KIND = 'controller';
const SAMPLE_GEN_TYPE = 'source.sample-gen';
const ALWAYS_ON_TYPE = 'source.audio-in';
const SELF_POWER = 'selfPoweredMode';
/** What one engine world holds; more are dropped. */
export const ENGINE_MAX_BLOCKS = 512;
/** The longest list a report holds. */
const MAX_LISTED = 100;

export interface Issue {
  block?: string;
  field?: string;
  message: string;
}
export interface Pair {
  a: string;
  b: string;
  distance: number;
  /** The larger catchment of the two: how far apart they may be and still connect. */
  catchment: number;
  reason?: string;
}
export interface ValidationReport {
  valid: boolean;
  errors: Issue[];
  warnings: Issue[];
  connections: Pair[];
  missing: Pair[];
  unexpected: Pair[];
  /** Blocks that had power during the check run. */
  powered: string[];
  /** Emitters that fired and Lasers that shone during the check run. */
  firing: string[];
  link?: string;
}
export interface ValidateOptions {
  site: string;
  intended?: [string, string][];
}

interface PlacedBlock {
  id: string;
  type: string;
  x: number;
  y: number;
  params: Record<string, unknown>;
  def: CatalogueBlock;
}

/** Why `value` is too big to be a patch, or null. */
export const oversize = (what: string, value: unknown): string | null =>
  new TextEncoder().encode(JSON.stringify(value)).length > MAX_PATCH_BYTES
    ? `${what} is over the ${MAX_PATCH_BYTES / 1024} KiB limit for a patch`
    : null;

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
/** The engine reads booleans as 0 and 1 (loadPatch), so saved patches mix the two. */
const valueType = (value: unknown) =>
  value === null
    ? 'null'
    : typeof value === 'boolean' || typeof value === 'number'
      ? 'number or boolean'
      : typeof value;

function checkParams(block: PlacedBlock, errors: Issue[]) {
  for (const [key, value] of Object.entries(block.params)) {
    const param = block.def.params.find((candidate) => candidate.key === key);
    const issue = (message: string) =>
      errors.push({ block: block.id, field: `params.${key}`, message });
    if (key === SELF_POWER && Number(value) !== 0)
      issue(
        `${block.id}: selfPoweredMode is for engine tests; power it with a Power, Toggle or Pulse`,
      );
    if (!param) {
      if (!block.def.internalKeys.includes(key))
        issue(`${block.id}: unknown param "${key}" for ${block.type}`);
      continue;
    }
    if (param.default !== null && valueType(param.default) !== valueType(value)) {
      issue(`${block.id}.${key} must be a ${valueType(param.default)}, not ${valueType(value)}`);
      continue;
    }
    const number = typeof value === 'boolean' ? Number(value) : value;
    if (
      typeof number === 'number' &&
      param.min !== undefined &&
      param.max !== undefined &&
      (number < param.min || number > param.max)
    )
      issue(`${block.id}.${key} = ${number} is out of range ${param.min} to ${param.max}`);
  }
}

function checkTarget(block: PlacedBlock, byId: Map<string, PlacedBlock>, errors: Issue[]) {
  const target = block.params.target;
  if (typeof target !== 'string' || target === '') return;
  const colon = target.lastIndexOf(':');
  const other = byId.get(target.slice(0, colon));
  const key = target.slice(colon + 1);
  if (colon < 0 || !other?.def.params.some((param) => param.key === key))
    errors.push({
      block: block.id,
      field: 'params.target',
      message: `${block.id}: target "${target}" must be "<block id>:<param key>" naming a block in this patch and one of its params`,
    });
}

function checkRefs(block: PlacedBlock, refs: unknown, errors: Issue[]) {
  const track = block.params.track;
  if (typeof track !== 'string' || !/^(freesound|file):/.test(track)) return;
  const issue = (message: string) =>
    errors.push({ block: block.id, field: 'params.track', message: `${block.id}: ${message}` });
  if (!isRecord(refs) || !(track in refs)) {
    issue(
      `track "${track}" has no entry in refs; leave track out to use the block's default sound`,
    );
    return;
  }
  const ref = readRef(refs[track]);
  if (!ref)
    issue(`refs["${track}"] needs its provider, and for Freesound a numeric id, name and username`);
  else if (ref.provider === 'freesound' && 'preview' in ref && !onFreesoundCdn(ref.preview))
    issue(`refs["${track}"].preview must be on Freesound's CDN; leave it out to look the sound up`);
}

const MAX_LABEL_LENGTH = 200;
/** A label's dot this close to a block's centre is drawn over it. */
const LABEL_CLEARANCE = 1.5;

function checkLabels(labels: unknown, blocks: PlacedBlock[], errors: Issue[], warnings: Issue[]) {
  if (labels === undefined) return;
  if (!Array.isArray(labels)) {
    errors.push({ field: 'labels', message: 'labels must be an array of { id, text, x, y }' });
    return;
  }
  labels.forEach((label: unknown, index) => {
    const field = `labels[${index}]`;
    if (
      !isRecord(label) ||
      typeof label.text !== 'string' ||
      !Number.isFinite(label.x) ||
      !Number.isFinite(label.y)
    ) {
      errors.push({ field, message: `${field} needs text and numeric x and y` });
      return;
    }
    if (!label.text.trim() || label.text.length > MAX_LABEL_LENGTH)
      errors.push({ field, message: `${field}.text must be 1 to ${MAX_LABEL_LENGTH} characters` });
    const [x, y] = [Number(label.x), Number(label.y)];
    const under = blocks.find((block) => Math.hypot(block.x - x, block.y - y) < LABEL_CLEARANCE);
    if (under)
      warnings.push({
        field,
        message: `${field} "${label.text}" sits on ${under.id}; move it clear`,
      });
  });
}

function checkRecipe(block: PlacedBlock, errors: Issue[]) {
  if (block.type === SAMPLE_GEN_TYPE && 'seed' in block.params && !usableRecipe(block.params.seed))
    errors.push({
      block: block.id,
      field: 'params.seed',
      message: `${block.id}.seed is not a recipe BlokDust makes; leave it out and set sound instead`,
    });
}

/** The patch's blocks, checked and placed. */
function placeBlocks(list: unknown[], refs: unknown, errors: Issue[]) {
  const blocks: PlacedBlock[] = [];
  const byId = new Map<string, PlacedBlock>();
  for (const [index, raw] of list.entries()) {
    const where = `blocks[${index}]`;
    if (!isRecord(raw) || typeof raw.id !== 'string' || raw.id === '') {
      errors.push({ field: where, message: `${where} needs a string id` });
      continue;
    }
    const def = typeof raw.type === 'string' ? blockById(raw.type) : undefined;
    if (!def) {
      errors.push({
        block: raw.id,
        field: 'type',
        message: `${raw.id}: unknown block type "${String(raw.type)}"`,
      });
      continue;
    }
    if (byId.has(raw.id)) {
      errors.push({ block: raw.id, field: 'id', message: `duplicate block id "${raw.id}"` });
      continue;
    }
    for (const axis of ['x', 'y'] as const)
      if (typeof raw[axis] !== 'number' || !Number.isFinite(raw[axis]))
        errors.push({
          block: raw.id,
          field: axis,
          message: `${raw.id}: ${axis} must be a number of grid cells`,
        });
      else if (!Number.isInteger(raw[axis]))
        errors.push({
          block: raw.id,
          field: axis,
          message: `${raw.id}: ${axis} must be a whole number of grid cells`,
        });
    if (raw.params !== undefined && !isRecord(raw.params))
      errors.push({
        block: raw.id,
        field: 'params',
        message: `${raw.id}: params must be an object`,
      });
    const block: PlacedBlock = {
      id: raw.id,
      type: def.id,
      x: Number(raw.x),
      y: Number(raw.y),
      params: isRecord(raw.params) ? raw.params : {},
      def,
    };
    byId.set(block.id, block);
    blocks.push(block);
    checkParams(block, errors);
    checkRefs(block, refs, errors);
    checkRecipe(block, errors);
  }
  for (const block of blocks) checkTarget(block, byId, errors);
  return { blocks, byId };
}

/** The shape checks: everything that would stop the patch loading as meant. */
function structure(input: unknown) {
  const errors: Issue[] = [];
  const warnings: Issue[] = [];
  const blocks: PlacedBlock[] = [];
  if (!isRecord(input))
    return { errors: [{ message: 'a patch is a JSON object' }], warnings, blocks };
  const tooBig = oversize('the patch', input);
  if (tooBig) return { errors: [{ message: tooBig }], warnings, blocks };
  if (input.format !== 'blokdust.patch')
    errors.push({ field: 'format', message: 'format must be "blokdust.patch"' });
  if (input.version !== 2) errors.push({ field: 'version', message: 'version must be 2' });
  if (input.tempo !== undefined && typeof input.tempo !== 'number')
    errors.push({ field: 'tempo', message: 'tempo must be a number (BPM)' });
  if (!Array.isArray(input.blocks) || input.blocks.length === 0)
    errors.push({ field: 'blocks', message: 'blocks must be a non-empty array' });
  const list: unknown[] = Array.isArray(input.blocks) ? input.blocks : [];
  if (list.length > ENGINE_MAX_BLOCKS)
    return {
      errors: [
        {
          field: 'blocks',
          message: `the patch has ${list.length} blocks: more than ${ENGINE_MAX_BLOCKS} is more than the engine holds`,
        },
      ],
      warnings,
      blocks,
    };
  if (input.macros !== undefined)
    errors.push({
      field: 'macros',
      message: 'patches made here have no Stages: leave out macros',
    });
  const placed = placeBlocks(list, input.refs, errors);
  const byId = placed.byId;
  checkLabels(input.labels, placed.blocks, errors, warnings);
  blocks.push(...placed.blocks);
  for (const pair of Array.isArray(input.connectionOrder) ? input.connectionOrder : [])
    if (!Array.isArray(pair) || !pair.every((id) => typeof id === 'string' && byId.has(id)))
      warnings.push({
        field: 'connectionOrder',
        message: `connectionOrder entry ${JSON.stringify(pair)} names unknown blocks and is ignored`,
      });
  return { errors, warnings, blocks };
}

const keyOf = (a: string, b: string) => [a, b].sort().join('\u0000');

function pairOf(byId: Map<string, PlacedBlock>, a: string, b: string): Pair {
  const first = byId.get(a);
  const second = byId.get(b);
  if (!first || !second) return { a, b, distance: NaN, catchment: 0 };
  return {
    a,
    b,
    distance: Math.round(Math.hypot(first.x - second.x, first.y - second.y) * 1000) / 1000,
    catchment: Math.max(first.def.catchment, second.def.catchment),
  };
}

function whyMissing(
  module: WebAssembly.Module,
  byId: Map<string, PlacedBlock>,
  pair: Pair,
): string {
  const first = byId.get(pair.a);
  const second = byId.get(pair.b);
  if (!first || !second) return 'names a block that is not in the patch';
  if (!typesConnect(module, first.type, second.type))
    return `${first.def.name} (${first.def.kind}) and ${second.def.name} (${second.def.kind}) never connect`;
  if (pair.distance > pair.catchment)
    return `${pair.distance} cells apart; they connect within ${pair.catchment}`;
  return 'the engine did not connect them';
}

function runWarnings(
  blocks: PlacedBlock[],
  connections: [string, string][],
  run: ReturnType<typeof runPatch>,
) {
  const warnings: Issue[] = [];
  const played = new Set(
    connections.flatMap(([a, b]) => {
      const kinds = [a, b].map((id) => blocks.find((block) => block.id === id)?.def.kind);
      return kinds.includes(CONTROLLER_KIND) ? [a, b] : [];
    }),
  );
  for (const block of blocks) {
    if (played.has(block.id)) continue;
    if (
      block.def.kind === 'audio-source' &&
      block.type !== ALWAYS_ON_TYPE &&
      !run.powered.has(block.id)
    )
      warnings.push({
        block: block.id,
        message: `${block.id} is never powered in the first ${RUN_SECONDS} s, so it stays silent: put a Power, Toggle or Pulse within reach, aim an Emitter or Laser at it, or connect a keyboard`,
      });
    if (block.type === 'power.emitter' && !run.fired.has(block.id))
      warnings.push({
        block: block.id,
        message: `${block.id} never fires in the first ${RUN_SECONDS} s: put a Power, Toggle or Pulse within reach`,
      });
    if (block.type === 'power.laser' && !run.powered.has(block.id))
      warnings.push({
        block: block.id,
        message: `${block.id} never shines: put a Power, Toggle or Pulse within reach`,
      });
  }
  for (const [index, block] of blocks.entries())
    for (const other of blocks.slice(index + 1))
      if (Math.hypot(block.x - other.x, block.y - other.y) < 2)
        warnings.push({
          block: block.id,
          message: `${block.id} and ${other.id} overlap; keep blocks at least 2 cells apart`,
        });
  return warnings;
}

const firstOf = <T>(list: T[], more: (count: number) => T): T[] =>
  list.length > MAX_LISTED ? [...list.slice(0, MAX_LISTED), more(list.length - MAX_LISTED)] : list;

/** The report with each list cut to its first entries, so a crowded patch answers briefly. */
function bounded(report: ValidationReport): ValidationReport {
  const cut = (['connections', 'missing', 'unexpected'] as const).filter(
    (list) => report[list].length > MAX_LISTED,
  );
  for (const list of cut) report[list] = report[list].slice(0, MAX_LISTED);
  if (cut.length)
    report.warnings.push({
      message: `only the first ${MAX_LISTED} of ${cut.join(', ')} are listed`,
    });
  report.errors = firstOf(report.errors, (count) => ({ message: `and ${count} more errors` }));
  report.warnings = firstOf(report.warnings, (count) => ({
    message: `and ${count} more warnings`,
  }));
  return report;
}

export async function validatePatch(
  module: WebAssembly.Module,
  input: unknown,
  options: ValidateOptions,
): Promise<ValidationReport> {
  const { errors, warnings, blocks } = structure(input);
  const report: ValidationReport = {
    valid: false,
    errors,
    warnings,
    connections: [],
    missing: [],
    unexpected: [],
    powered: [],
    firing: [],
  };
  if (errors.length) return bounded(report);
  const patch = input as Patch;
  const byId = new Map(blocks.map((block) => [block.id, block]));
  const run = runPatch(module, patch, RUN_SECONDS);
  report.connections = run.connections.map(([a, b]) => pairOf(byId, a, b));
  report.powered = [...run.powered].sort();
  report.firing = blocks
    .filter((block) =>
      block.type === 'power.laser' ? run.powered.has(block.id) : run.fired.has(block.id),
    )
    .map((block) => block.id)
    .sort();
  for (const warning of runWarnings(blocks, run.connections, run)) warnings.push(warning);
  if (options.intended) {
    const made = new Set(run.connections.map(([a, b]) => keyOf(a, b)));
    const wanted = new Set(options.intended.map(([a, b]) => keyOf(a, b)));
    report.missing = options.intended
      .filter(([a, b]) => !made.has(keyOf(a, b)))
      .map(([a, b]) => {
        const pair = pairOf(byId, a, b);
        return { ...pair, reason: whyMissing(module, byId, pair) };
      });
    report.unexpected = report.connections
      .filter((pair) => !wanted.has(keyOf(pair.a, pair.b)))
      .map((pair) => ({
        ...pair,
        reason: `connected because they are within ${pair.catchment}; move them further apart`,
      }));
  }
  report.valid = true;
  report.link = await shareLink(options.site, patch);
  return bounded(report);
}
