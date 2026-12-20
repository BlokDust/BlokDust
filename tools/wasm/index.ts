// bd wasm — Emscripten toolchain + WASM engine build + WASM≡native golden test.
//   pnpm bd wasm setup    install the pinned emsdk (engine/emsdk-version) into .cache/emsdk (needs Python ≥ 3.10)
//   pnpm bd wasm build    build build/wasm/engine/blokdust.wasm and copy it to web/public/
//   pnpm bd wasm test     render every tests/golden fixture through the WASM engine in Node (128-frame blocks, like
//                         an AudioWorklet) and require the native golden hashes exactly
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import {
  WasmEngine,
  hashAudio,
  hashEvents,
  hashStereo,
  hex,
  FNV_OFFSET,
} from '../../web/src/engine/wasmEngine.ts';
import { fixtureMidi, type FixtureMidi } from '../../web/src/input/fixtureMidi.ts';
import { loadPatch, type Patch, type ScriptOp } from '../../web/src/patch/loadPatch.ts';

const EMSDK = '.cache/emsdk';
const WASM = 'build/wasm/engine/blokdust.wasm';
const version = readFileSync('engine/emsdk-version', 'utf8').trim();
const python = () =>
  ['python3.13', 'python3.12', 'python3.11', 'python3.10']
    .map((name) =>
      spawnSync('sh', ['-c', `command -v ${name}`], { encoding: 'utf8' }).stdout.trim(),
    )
    .find(Boolean);
const sh = (cmd: string, env: Record<string, string> = {}) => {
  const result = spawnSync('bash', ['-c', cmd], {
    stdio: ['ignore', 'inherit', 'inherit'],
    env: { ...process.env, ...env },
  });
  if (result.status !== 0) throw new Error(`failed: ${cmd}`);
};

function setup() {
  const py = python();
  if (!py) throw new Error('emsdk needs Python >= 3.10 (e.g. `uv python install 3.12`)');
  if (!existsSync(EMSDK))
    sh(`git clone -q --depth 1 https://github.com/emscripten-core/emsdk.git ${EMSDK}`);
  sh(`cd ${EMSDK} && ./emsdk install ${version} && ./emsdk activate ${version}`, {
    EMSDK_PYTHON: py,
  });
}

function build() {
  if (!existsSync(`${EMSDK}/emsdk_env.sh`))
    throw new Error('emsdk missing: run `pnpm bd wasm setup`');
  sh(
    `source ${EMSDK}/emsdk_env.sh >/dev/null 2>&1 && cmake --preset wasm >/dev/null && cmake --build --preset wasm -j 8`,
    { EMSDK_PYTHON: python() ?? '' },
  );
  mkdirSync('web/public', { recursive: true });
  copyFileSync(WASM, 'web/public/blokdust.wasm');
  console.error(`built ${WASM} (${readFileSync(WASM).length} bytes) → web/public/blokdust.wasm`);
}

interface Fixture {
  patch: Patch;
  script?: ScriptOp[];
  render?: { seconds?: number; sampleRate?: number };
  input?: { frequency?: number; gain?: number };
  midi?: FixtureMidi;
}
interface Expected {
  audioHash: string;
  eventHash: string;
  eventCount: number;
}

export function renderWasm(module: WebAssembly.Module, fixture: Fixture, block = 128) {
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

function test() {
  if (!existsSync(WASM)) build();
  const module = new WebAssembly.Module(readFileSync(WASM));
  const results = readdirSync('tests/golden')
    .filter((file) => file.endsWith('.json'))
    .sort()
    .map((file) => {
      const name = basename(file, '.json');
      const fixture = JSON.parse(readFileSync(join('tests/golden', file), 'utf8')) as Fixture;
      const exp = JSON.parse(readFileSync(join('tests/golden/expected', file), 'utf8')) as Expected;
      const runs = [128, 4096].map((b) => renderWasm(module, fixture, b)); // worklet quantum and a large block
      const ok = runs.every(
        (run) =>
          run.audioHash === exp.audioHash &&
          run.eventHash === exp.eventHash &&
          run.eventCount === exp.eventCount,
      );
      return {
        name,
        ok,
        wasm: runs[0],
        native: { audioHash: exp.audioHash, eventHash: exp.eventHash, eventCount: exp.eventCount },
      };
    });
  for (const result of results.filter((each) => !each.ok))
    console.error(
      `MISMATCH ${result.name}: wasm ${JSON.stringify(result.wasm)} native ${JSON.stringify(result.native)}`,
    );
  console.log(
    JSON.stringify({
      fixtures: results.length,
      identical: results.filter((result) => result.ok).length,
      wasmBytes: readFileSync(WASM).length,
    }),
  );
  if (results.some((result) => !result.ok)) process.exit(1);
}

const cmd = process.argv[2];
if (cmd === 'setup') setup();
else if (cmd === 'build') build();
else if (cmd === 'test') test();
else {
  console.error('usage: bd wasm setup | build | test');
  process.exit(2);
}
