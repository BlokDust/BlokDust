import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { WASM, buildWasm, cargo } from '../lib/cargo.ts';

export interface EngineBuild {
  /** Shared libraries which between them export the web page's, the SDK's and the maths functions. */
  libraries: string[];
  wasm: string | undefined;
}

const LIBRARY_SUFFIX =
  process.platform === 'darwin' ? 'dylib' : process.platform === 'win32' ? 'dll' : 'so';
const NLOHMANN_JSON = 'build/release/_deps/nlohmann_json-src/include';

function must(command: string, values: string[], cwd = '.'): string {
  const result = spawnSync(command, values, {
    encoding: 'utf8',
    cwd,
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  if (result.status !== 0) throw new Error(`failed: ${command} ${values.join(' ')}`);
  return result.stdout.trim();
}

const rustLibraries = (targetDir: string) =>
  ['wasm', 'native'].map((name) => `${targetDir}/release/libblokdust_${name}.${LIBRARY_SUFFIX}`);

function buildRust(root: string): EngineBuild {
  const targetDir = resolve(root, 'build/cargo');
  cargo(['build', '--release', '-p', 'blokdust-wasm', '-p', 'blokdust-native'], root);
  return { libraries: rustLibraries(targetDir), wasm: buildWasm(root) };
}

/** Engines from before the Rust one: every C++ source in one library. */
function buildCpp(root: string): EngineBuild {
  const library = resolve(root, `libreference.${LIBRARY_SUFFIX}`);
  if (!existsSync(library)) {
    if (!existsSync(NLOHMANN_JSON)) must('cmake', ['--preset', 'release']);
    const version = JSON.parse(readFileSync(`${root}/package.json`, 'utf8')) as { version: string };
    const [major, minor, patch] = version.version.split('.');
    const engine = `${root}/engine`;
    must('sh', [
      '-c',
      [
        'clang++ -std=c++20 -O3 -DNDEBUG -shared -fPIC -ffp-contract=off -fno-fast-math -w',
        `-DBD_VERSION_MAJOR=${major} -DBD_VERSION_MINOR=${minor} -DBD_VERSION_PATCH=${patch}`,
        `-I${engine}/include -I${engine}/patch/include -I${engine}/sdk/include -I${engine}/sdk/src`,
        `-I${NLOHMANN_JSON} -o ${library}`,
        `${engine}/src/*.cpp ${engine}/wasm/bindings.cpp ${engine}/patch/src/*.cpp ${engine}/sdk/src/*.cpp`,
      ].join(' '),
    ]);
  }
  return { libraries: [library], wasm: cppWasm(root) };
}

function cppWasm(root: string): string | undefined {
  const wasm = `${root}/reference.wasm`;
  const emsdk = process.env.EMSDK ?? '.cache/emsdk';
  if (existsSync(wasm)) return wasm;
  if (!existsSync(`${emsdk}/emsdk_env.sh`)) {
    console.error('no Emscripten (EMSDK): the C++ reference has no WASM to compare with');
    return undefined;
  }
  const build = `cd ${root} && cmake --preset wasm && cmake --build --preset wasm -j 8`;
  must('bash', ['-c', `source ${resolve(emsdk)}/emsdk_env.sh >&2 && (${build}) >&2`]);
  must('cp', [`${root}/build/wasm/engine/blokdust.wasm`, wasm]);
  return wasm;
}

export function buildReference(ref: string): EngineBuild & { commit: string } {
  const commit = must('git', ['rev-parse', '--verify', `${ref}^{commit}`]);
  const root = `.cache/parity/${commit.slice(0, 12)}`;
  if (!existsSync(root)) {
    mkdirSync(root, { recursive: true });
    must('sh', ['-c', `git archive ${commit} | tar -x -C ${root}`]);
  }
  const build = existsSync(`${root}/engine/Cargo.toml`) ? buildRust(root) : buildCpp(root);
  return { ...build, commit };
}

export function buildCandidate(): EngineBuild & { runner: string } {
  const build = buildRust('.');
  cargo(['build', '--release', '-p', 'blokdust-parity']);
  return { ...build, wasm: WASM, runner: 'build/cargo/release/blokdust-parity' };
}
