// Play an example through the engine: what connected, what got power, what fired and hit, and how
// loud it is over time, so a silent or clipping example fails before anyone hears it.
import { BLOCKS } from '../../web/src/generated/blocks.gen.ts';
import { EventType, WasmEngine } from '../../web/src/engine/wasmEngine.ts';
import { loadPatch, type Patch, type ScriptOp } from '../../web/src/patch/loadPatch.ts';
import { validatePatch } from '../../mcp/src/validate.ts';

const SAMPLE_RATE = 48000;
const FRAMES = 128;
const WINDOW_SECONDS = 1;
const SILENT_DB = -60;
const CLIP_PEAK = 0.99;
const SAMPLE_TYPES = new Set([
  'source.sample',
  'source.granular',
  'source.sample-gen',
  'source.microphone',
  'source.audio-in',
]);

export interface CheckOptions {
  seconds: number;
  /** Notes the example's keyboard plays during the run, as [second, midi note, seconds held]. */
  keys?: [number, number, number][];
  site: string;
}
export interface CheckResult {
  errors: string[];
  warnings: string[];
  connections: [string, string][];
  powered: string[];
  emits: Record<string, number>;
  hits: Record<string, number>;
  /** Loudness per second, in dBFS (RMS of both channels). */
  levels: number[];
  peak: number;
  link?: string;
}

const EVENT_NAMES = Object.fromEntries(
  Object.entries(EventType).map(([key, value]) => [value, key.toLowerCase()]),
);
const db = (rms: number) => (rms > 0 ? Math.round(20 * Math.log10(rms)) : -120);

function keyScript(patch: Patch, keys: [number, number, number][]): ScriptOp[] {
  const controller =
    patch.blocks.find((block) => block.type.startsWith('input.') && block.type !== 'input.stage-in')
      ?.type ?? 'input.computer-keyboard';
  return keys.flatMap(([at, note, held]) => [
    { op: 'noteOn', atSample: Math.round(at * SAMPLE_RATE), note, controller },
    {
      op: 'noteOff',
      atSample: Math.round((at + held) * SAMPLE_RATE),
      note,
      controller,
    },
  ]);
}

export async function checkExample(
  module: WebAssembly.Module,
  patch: Patch,
  options: CheckOptions,
): Promise<CheckResult> {
  const report = await validatePatch(module, patch, {
    site: options.site,
    intended: patch.connectionOrder ?? [],
  });
  const errors = report.errors.map((issue) => issue.message);
  const warnings = report.warnings.map((issue) => issue.message);
  for (const pair of report.missing)
    errors.push(`${pair.a} and ${pair.b} should connect: ${pair.reason ?? 'they do not'}`);
  for (const pair of report.unexpected)
    errors.push(
      `${pair.a} and ${pair.b} connect but are not in connectionOrder (${pair.distance} apart)`,
    );

  const loaded = loadPatch(patch, options.keys ? keyScript(patch, options.keys) : []);
  const engine = WasmEngine.fromModule(module, SAMPLE_RATE, loaded.seed);
  const names = new Map([...loaded.ids].map(([name, id]) => [id, name]));
  const name = (id: number) => names.get(id) ?? String(id);
  const emits: Record<string, number> = {};
  const hits: Record<string, number> = {};
  const powered = new Set<string>();
  const levels: number[] = [];
  let peak = 0;
  try {
    for (const command of loaded.commands)
      if (!engine.push(command)) {
        engine.process(FRAMES);
        engine.push(command);
      }
    const windowFrames = WINDOW_SECONDS * SAMPLE_RATE;
    let sum = 0,
      count = 0;
    for (let done = 0; done < options.seconds * SAMPLE_RATE; done += FRAMES) {
      const { left, right } = engine.process(FRAMES);
      for (let i = 0; i < FRAMES; i++) {
        sum += left[i] * left[i] + right[i] * right[i];
        peak = Math.max(peak, Math.abs(left[i]), Math.abs(right[i]));
      }
      count += FRAMES * 2;
      if ((done + FRAMES) % windowFrames < FRAMES) {
        levels.push(db(Math.sqrt(sum / count)));
        sum = 0;
        count = 0;
      }
      for (const id of engine.powered()) powered.add(name(id));
      for (const event of engine.drainEvents()) {
        if (event.type === EventType.Emit)
          emits[name(event.block)] = (emits[name(event.block)] ?? 0) + 1;
        if (event.type !== EventType.Emit && event.type <= EventType.Split) {
          const key = `${EVENT_NAMES[event.type]}:${name(event.block)}`;
          hits[key] = (hits[key] ?? 0) + 1;
        }
      }
    }
  } finally {
    engine.dispose();
  }
  const needsSample = patch.blocks.some((block) => SAMPLE_TYPES.has(block.type));
  if (!needsSample && levels.every((level) => level <= SILENT_DB))
    errors.push('silent: no second of the run is louder than the silence floor');
  if (peak > CLIP_PEAK) warnings.push(`peaks at ${peak.toFixed(2)}: it may clip`);
  const known = new Set(BLOCKS.map((block) => block.id));
  for (const block of patch.blocks)
    if (!known.has(block.type)) errors.push(`${block.id}: unknown type ${block.type}`);
  return {
    errors,
    warnings,
    connections: report.connections.map((pair) => [pair.a, pair.b]),
    powered: [...powered].sort(),
    emits,
    hits,
    levels,
    peak: Math.round(peak * 1000) / 1000,
    ...(report.link ? { link: report.link } : {}),
  };
}
