// ARCHITECTURE-0002, SPEC-SHARING-MCP R5a: the engine decides connections and power.
import { BLOCKS } from '../../web/src/generated/blocks.gen.ts';
import {
  type Command,
  CommandType,
  EventType,
  WasmEngine,
} from '../../web/src/engine/wasmEngine.ts';
import { loadPatch, type Patch } from '../../web/src/patch/loadPatch.ts';

const SAMPLE_RATE = 48000;
const FRAMES = 128;
/** At least one simulation tick, so queued commands have applied. */
const TICK_FRAMES = 256;

export interface EngineRun {
  /** Connected pairs of patch block ids. */
  connections: [string, string][];
  /** Blocks that had power at some point in the run. */
  powered: Set<string>;
  /** Emitters that fired. */
  fired: Set<string>;
}

/** Queue every command, draining a full queue once; a command the engine still refuses throws. */
function pushAll(engine: WasmEngine, commands: Command[]) {
  for (const command of commands)
    if (!engine.push(command)) {
      engine.process(FRAMES);
      if (!engine.push(command))
        throw new Error(`the engine refused a command for block ${command.stage ?? command.id}`);
    }
  engine.process(TICK_FRAMES);
}

function started(module: WebAssembly.Module, patch: Patch) {
  const loaded = loadPatch(patch);
  const engine = WasmEngine.fromModule(module, SAMPLE_RATE, loaded.seed);
  try {
    pushAll(engine, loaded.commands);
  } catch (error) {
    engine.dispose();
    throw error;
  }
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

const tables = new WeakMap<WebAssembly.Module, Set<string>>();
const pairKey = (a: string, b: string) => [a, b].sort().join(' ');

const SECOND = ' second';

/** Every pair of block types that connect: two of each type on the same spot, read once. */
export function connectingTypes(module: WebAssembly.Module): Set<string> {
  const known = tables.get(module);
  if (known) return known;
  const { engine, name } = started(module, {
    blocks: BLOCKS.flatMap((block) =>
      [block.id, block.id + SECOND].map((id) => ({ id, type: block.id, x: 0, y: 0 })),
    ),
  });
  const typeOf = (id: string) => id.replace(SECOND, '');
  const table = new Set(pairsOf(engine, name).map(([a, b]) => pairKey(typeOf(a), typeOf(b))));
  engine.dispose();
  tables.set(module, table);
  return table;
}

export const typesConnect = (module: WebAssembly.Module, a: string, b: string): boolean =>
  connectingTypes(module).has(pairKey(a, b));

const typeIndex = new Map(BLOCKS.map((block, index) => [block.id, index]));

/** An empty world to try positions in: add blocks once, move them, read their connections. */
export class Sandbox {
  private readonly engine: WasmEngine;
  private readonly ids = new Map<string, number>();
  private readonly names = new Map<number, string>();

  constructor(module: WebAssembly.Module) {
    this.engine = WasmEngine.fromModule(module, SAMPLE_RATE, 1);
  }

  private settle() {
    this.engine.process(TICK_FRAMES);
  }

  add(id: string, type: string, x: number, y: number): void {
    const engineId = this.ids.size + 1;
    this.ids.set(id, engineId);
    this.names.set(engineId, id);
    this.engine.push({
      type: CommandType.AddBlock,
      id: engineId,
      blockType: typeIndex.get(type) ?? 0,
      x,
      y,
    });
    this.settle();
  }

  move(id: string, x: number, y: number): void {
    this.engine.push({ type: CommandType.MoveBlock, id: this.ids.get(id) ?? 0, x, y });
    this.settle();
  }

  neighbours(id: string): Set<string> {
    const packed = this.engine.connections();
    const own = this.ids.get(id);
    const found = new Set<string>();
    for (let index = 0; index < packed.length; index += 2) {
      const [a, b] = [packed[index], packed[index + 1]];
      if (a === own) found.add(this.names.get(b) ?? '');
      if (b === own) found.add(this.names.get(a) ?? '');
    }
    return found;
  }

  dispose(): void {
    this.engine.dispose();
  }
}
