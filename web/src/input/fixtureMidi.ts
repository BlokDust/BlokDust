// A fixture's recorded MIDI through each MIDI Input block's own parser, in the order the native
// `bd render` applies it (engine/tools/render/main.cpp): streams by block id, then by sample.
import type { Command } from '../engine/wasmEngine.ts';
import { BLOCKS } from '../generated/blocks.gen.ts';
import type { Patch } from '../patch/loadPatch.ts';
import { MpeParser } from './mpe.ts';

export type FixtureMidi = Record<string, [number, number, number, number][]>;

const MIDI_INPUT = 'input.midi-controller';

export function fixtureMidi(
  midi: FixtureMidi,
  patch: Patch,
  ids: Map<string, number>,
): { at: number; commands: Command[] }[] {
  const type = BLOCKS.findIndex((definition) => definition.id === MIDI_INPUT);
  const defaults = Object.fromEntries(
    BLOCKS[type].params.map((param) => [param.key, param.default]),
  );
  const messages: { at: number; parser: MpeParser; bytes: [number, number, number] }[] = [];
  for (const name of Object.keys(midi).sort()) {
    const block = patch.blocks.find((b) => b.id === name);
    const id = ids.get(name);
    if (block?.type !== MIDI_INPUT || id === undefined)
      throw new Error(`midi.${name} needs a MIDI Input block`);
    const params = { ...defaults, ...block.params };
    const parser = new MpeParser(id, type);
    parser.setSettings({
      mpe: !!params.mpe,
      memberBendRange: typeof params.bendRange === 'number' ? params.bendRange : 48,
    });
    for (const [at, status, d1, d2] of midi[name])
      messages.push({ at, parser, bytes: [status & 0xff, d1 & 0x7f, d2 & 0x7f] });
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
