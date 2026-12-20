// A fixture's recorded MIDI through each MIDI Input block's own parser, in the order the native
// `bd render` applies it (engine/tools/render/main.cpp): streams by block id, then by sample.
import type { Command } from '../engine/wasmEngine.ts';
import { BLOCKS } from '../generated/blocks.gen.ts';
import type { Patch, PatchBlock, ScriptOp } from '../patch/loadPatch.ts';
import { MpeParser } from './mpe.ts';

export type FixtureMidi = Record<string, [number, number, number, number][]>;

const MIDI_INPUT = 'input.midi-controller';
const PARSER_PARAMS = new Set(['mpe', 'bendRange']);

const atStart = (op: ScriptOp) => (op.atSample ?? 0) <= 0;

const byte = (value: unknown, max: number) =>
  Number.isInteger(value) && (value as number) >= 0 && (value as number) <= max;

/** A MIDI Input block's params once the patch and the script's opening ops have applied. */
function startParams(name: string, patch: Patch, script: ScriptOp[]) {
  let block: PatchBlock | undefined = patch.blocks.find((each) => each.id === name);
  const params: Record<string, unknown> = { ...block?.params };
  for (const op of script) {
    if (op.op === 'add' && op.block.id === name && atStart(op)) {
      block = op.block;
      Object.assign(params, op.block.params);
    } else if (op.op === 'set' && op.block === name && PARSER_PARAMS.has(op.param)) {
      if (!atStart(op))
        throw new Error(`midi.${name}: the script may set mpe or bendRange only at the start`);
      params[op.param] = op.value;
    }
  }
  return block?.type === MIDI_INPUT ? params : undefined;
}

export function fixtureMidi(
  midi: FixtureMidi,
  fixture: { patch: Patch; script?: ScriptOp[]; frames: number },
  ids: Map<string, number>,
): { at: number; commands: Command[] }[] {
  const type = BLOCKS.findIndex((definition) => definition.id === MIDI_INPUT);
  const defaults = Object.fromEntries(
    BLOCKS[type].params.map((param) => [param.key, param.default]),
  );
  const messages: { at: number; parser: MpeParser; bytes: [number, number, number] }[] = [];
  for (const name of Object.keys(midi).sort()) {
    const blockParams = startParams(name, fixture.patch, fixture.script ?? []);
    const id = ids.get(name);
    if (!blockParams || id === undefined || !Array.isArray(midi[name]))
      throw new Error(`midi.${name} needs a MIDI Input block and a message array`);
    const params = { ...defaults, ...blockParams };
    const parser = new MpeParser(id, type);
    parser.setSettings({
      mpe: !!params.mpe,
      memberBendRange: typeof params.bendRange === 'number' ? params.bendRange : 48,
    });
    for (const message of midi[name] as readonly number[][]) {
      const [at, status, d1, d2] = message;
      if (
        message.length !== 4 ||
        !Number.isInteger(at) ||
        at < 0 ||
        at >= fixture.frames ||
        !byte(status, 0xff) ||
        !byte(d1, 0x7f) ||
        !byte(d2, 0x7f)
      )
        throw new Error(
          `midi.${name}: ${JSON.stringify(message)} is not [sample within the render, status 0-255, d1 0-127, d2 0-127]`,
        );
      messages.push({ at, parser, bytes: [status, d1, d2] });
    }
  }
  messages.sort((a, b) => a.at - b.at);
  return messages
    .filter(({ bytes }) => bytes[0] >= 0x80 && bytes[0] < 0xf0)
    .map(({ at, parser, bytes }) => ({ at, commands: parser.message(...bytes) }));
}

const TICKS_PER_SECOND = 240;

/** The web queues MIDI for the next simulation tick; the plugin applies it at its sample. They
 * render alike only when every message falls on a tick. */
export const midiOnTicks = (midi: FixtureMidi, sampleRate: number): boolean =>
  Object.values(midi).every((stream) =>
    stream.every(([at]) => (at * TICKS_PER_SECOND) % sampleRate === 0),
  );
