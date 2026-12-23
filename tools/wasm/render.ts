import {
  FNV_OFFSET,
  WasmEngine,
  hashAudio,
  hashEvents,
  hashStereo,
  hex,
} from '../../web/src/engine/wasmEngine.ts';
import { fixtureMidi, type FixtureMidi } from '../../web/src/input/fixtureMidi.ts';
import { loadPatch, type Patch, type ScriptOp } from '../../web/src/patch/loadPatch.ts';

export interface Fixture {
  patch: Patch;
  script?: ScriptOp[];
  render?: { seconds?: number; sampleRate?: number };
  input?: { frequency?: number; gain?: number };
  midi?: FixtureMidi;
}

export interface Rendered {
  audioHash: string;
  eventHash: string;
  eventCount: number;
}

/** Renders a golden fixture as an AudioWorklet does, `block` frames at a time. */
export function renderWasm(module: WebAssembly.Module, fixture: Fixture, block = 128): Rendered {
  const loaded = loadPatch(fixture.patch, fixture.script ?? []);
  const sr = fixture.render?.sampleRate ?? 48000;
  const frames = Math.round((fixture.render?.seconds ?? 5) * sr);
  const engine = WasmEngine.fromModule(module, sr, loaded.seed);
  for (const command of loaded.commands)
    if (!engine.push(command)) throw new Error('command queue full');
  let audio = FNV_OFFSET,
    audioR = FNV_OFFSET,
    events = FNV_OFFSET,
    eventCount = 0;
  const input = fixture.input;
  const midi = fixture.midi ? fixtureMidi(fixture.midi, { ...fixture, frames }, loaded.ids) : [];
  let nextMidi = 0;
  for (let done = 0; done < frames;) {
    for (; nextMidi < midi.length && midi[nextMidi].at <= done; nextMidi++)
      for (const command of midi[nextMidi].commands) engine.applyNow(command);
    const count = Math.min(block, frames - done, (midi[nextMidi]?.at ?? frames) - done);
    const out = input
      ? engine.processTestSine(count, done, sr, input.frequency ?? 440, input.gain ?? 0.25)
      : engine.process(count);
    audio = hashAudio(out.left, audio);
    audioR = hashAudio(out.right, audioR);
    const ev = engine.drainEvents();
    eventCount += ev.length;
    events = hashEvents(ev, events);
    done += count;
  }
  engine.dispose();
  return { audioHash: hex(hashStereo(audio, audioR)), eventHash: hex(events), eventCount };
}
