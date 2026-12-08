// ARCHITECTURE-0002, SPEC-SHARING-MCP R5a: the engine decides connections and power.
import { EventType, WasmEngine } from '../../web/src/engine/wasmEngine.ts';
import { loadPatch, type Patch } from '../../web/src/patch/loadPatch.ts';

const SAMPLE_RATE = 48000;
const FRAMES = 128;

export interface EngineRun {
  /** Connected pairs of patch block ids. */
  connections: [string, string][];
  /** Blocks that had power at some point in the run. */
  powered: Set<string>;
  /** Emitters that fired. */
  fired: Set<string>;
}

function started(module: WebAssembly.Module, patch: Patch) {
  const loaded = loadPatch(patch);
  const engine = WasmEngine.fromModule(module, SAMPLE_RATE, loaded.seed);
  for (const command of loaded.commands) while (!engine.push(command)) engine.process(FRAMES);
  engine.process(FRAMES);
  const names = new Map([...loaded.ids].map(([name, id]) => [id, name]));
  const name = (id: number) => names.get(id) ?? String(id);
  return { engine, name };
}

function pairsOf(engine: WasmEngine, name: (id: number) => string): [string, string][] {
  const packed = engine.connections();
  const pairs: [string, string][] = [];
  for (let index = 0; index < packed.length; index += 2)
    pairs.push([name(packed[index]), name(packed[index + 1])]);
  return pairs;
}

/** Load the patch and run it for `seconds`, noting connections, power and what fired. */
export function runPatch(module: WebAssembly.Module, patch: Patch, seconds: number): EngineRun {
  const { engine, name } = started(module, patch);
  try {
    const connections = pairsOf(engine, name);
    const powered = new Set<string>();
    const fired = new Set<string>();
    for (let done = 0; done < seconds * SAMPLE_RATE; done += FRAMES) {
      engine.process(FRAMES);
      for (const id of engine.powered()) powered.add(name(id));
      for (const event of engine.drainEvents())
        if (event.type === EventType.Emit) fired.add(name(event.block));
    }
    return { connections, powered, fired };
  } finally {
    engine.dispose();
  }
}

const probed = new Map<string, boolean>();

/** Whether two block types connect at all when they sit on the same spot. */
export function typesConnect(module: WebAssembly.Module, a: string, b: string): boolean {
  const key = [a, b].sort().join(' ');
  const known = probed.get(key);
  if (known !== undefined) return known;
  const { engine, name } = started(module, {
    blocks: [
      { id: 'a', type: a, x: 0, y: 0 },
      { id: 'b', type: b, x: 0, y: 0 },
    ],
  });
  const connects = pairsOf(engine, name).length > 0;
  engine.dispose();
  probed.set(key, connects);
  return connects;
}
