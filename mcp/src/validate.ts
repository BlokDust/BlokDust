// SPEC-SHARING-MCP R5: what is wrong with a patch, what the engine made of it, and its link.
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
const STAGE_TYPE = 'source.stage';
const SAMPLE_GEN_TYPE = 'source.sample-gen';
const ALWAYS_ON_TYPE = 'source.audio-in';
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

/** Why `value` is too big to be a patch (SPEC-PATCH-FORMAT-V2 R6), or null. */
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

function checkRecipe(block: PlacedBlock, errors: Issue[]) {
  if (block.type === SAMPLE_GEN_TYPE && 'seed' in block.params && !usableRecipe(block.params.seed))
    errors.push({
      block: block.id,
      field: 'params.seed',
      message: `${block.id}.seed is not a recipe BlokDust makes; leave it out and set sound instead`,
    });
}

/** One world's blocks (the patch's, or a Stage's), checked and placed. */
function placeBlocks(list: unknown[], field: string, refs: unknown, errors: Issue[]) {
  const blocks: PlacedBlock[] = [];
  const byId = new Map<string, PlacedBlock>();
  for (const [index, raw] of list.entries()) {
    const where = `${field}[${index}]`;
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
  const listOf = (value: unknown): unknown[] => (Array.isArray(value) ? value : []);
  const macros = listOf(input.macros);
  const total =
    listOf(input.blocks).length +
    macros.reduce<number>(
      (sum, macro) => sum + listOf(isRecord(macro) ? macro.blocks : []).length,
      0,
    );
  if (total > ENGINE_MAX_BLOCKS)
    return {
      errors: [
        {
          field: 'blocks',
          message: `the patch has ${total} blocks, Stage contents included: more than ${ENGINE_MAX_BLOCKS} blocks is more than the engine holds`,
        },
      ],
      warnings,
      blocks,
    };
  const placed = placeBlocks(listOf(input.blocks), 'blocks', input.refs, errors);
  const byId = placed.byId;
  blocks.push(...placed.blocks);
  for (const pair of Array.isArray(input.connectionOrder) ? input.connectionOrder : [])
    if (!Array.isArray(pair) || !pair.every((id) => typeof id === 'string' && byId.has(id)))
      warnings.push({
        field: 'connectionOrder',
        message: `connectionOrder entry ${JSON.stringify(pair)} names unknown blocks and is ignored`,
      });
  for (const [index, macro] of macros.entries()) {
    const owner = isRecord(macro) && typeof macro.block === 'string' ? macro.block : '';
    if (byId.get(owner)?.type !== STAGE_TYPE)
      errors.push({
        field: 'macros',
        message: `macros entry for ${owner || JSON.stringify(macro)}: ${owner || 'it'} is not a Stage block in this patch`,
      });
    else
      placeBlocks(
        listOf(isRecord(macro) ? macro.blocks : []),
        `macros[${index}].blocks`,
        input.refs,
        errors,
      );
  }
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

const shines = (block: PlacedBlock, run: ReturnType<typeof runPatch>) =>
  block.params.selfPoweredMode === true || run.powered.has(block.id);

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
    if (block.type === 'power.laser' && !shines(block, run))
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
          message: `${block.id} and ${other.id} overlap on the stage; keep blocks at least 2 cells apart`,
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
      block.type === 'power.laser' ? shines(block, run) : run.fired.has(block.id),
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
