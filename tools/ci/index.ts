// bd ci — run the CI jobs locally (.github/workflows/ci.yml is manual-only to save Actions minutes).
//   pnpm bd ci                 all local jobs: checks, visual, web, engine (dev/release/asan/rtsan), miri, golden, parity
//   pnpm bd ci --only engine   one job (checks | visual | web | engine | miri | golden | parity | audio | wasm | plugin | ios)
//   pnpm bd ci --linux         also build + test the engine on Linux in Docker (if the daemon is running)
//   pnpm bd ci --windows       also run the Windows engine + plugin checks in the local VM (tools/win-vm)
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { setting } from '../lib/local-config.ts';

interface Step {
  job: string;
  name: string;
  cmd: string;
  when?: () => boolean;
  skipReason?: string;
}
const has = (bin: string) => spawnSync('sh', ['-c', `command -v ${bin}`]).status === 0;
// A missing program has no output (its spawn error leaves stdout empty).
function outputOf(command: string, args: string[]): string {
  const result = spawnSync(command, args, { encoding: 'utf8' });
  return result.error ? '' : result.stdout.trim();
}
// An iOS Simulator runtime is installed (Xcode → Settings → Components).
const iosSim = () =>
  process.platform === 'darwin' &&
  /^iOS /m.test(outputOf('xcrun', ['simctl', 'list', 'runtimes', 'available']));
// Miri comes only with a nightly toolchain.
const hasMiri = () => spawnSync('cargo', ['+nightly', 'miri', '--version']).status === 0;
// Upstream Clang with RealtimeSanitizer (Apple's Clang has none): $BLOKDUST_LLVM or Homebrew's llvm@22.
function upstreamLlvm(): string {
  const candidates = [process.env.BLOKDUST_LLVM, outputOf('brew', ['--prefix', 'llvm@22'])];
  return candidates.find((dir) => dir !== undefined && existsSync(`${dir}/bin/clang++`)) ?? '';
}
const dockerUp = () =>
  has('docker') && spawnSync('docker', ['info'], { stdio: 'ignore' }).status === 0;

const mergeBase = outputOf('git', ['merge-base', 'origin/main', 'HEAD']);
const engineChanged = () =>
  outputOf('git', ['diff', '--name-only', mergeBase, '--', 'engine', 'blocks']) !== '';
// A commit line `behaviour-change: <what>` says the engine is meant to differ from main's.
const changesBehaviour = () =>
  /^behaviour-change: ./m.test(outputOf('git', ['log', '--format=%B', `${mergeBase}..HEAD`]));

const steps: Step[] = [
  {
    job: 'checks',
    name: 'privacy check',
    cmd: 'node tools/bd.ts privacy check && node tools/bd.ts privacy selftest',
  },
  {
    job: 'checks',
    name: 'docs indexes + codegen current',
    cmd: 'node tools/bd.ts index --check && node tools/bd.ts docs check && node tools/bd.ts codegen --check',
  },
  { job: 'visual', name: 'block manifests vs v1 pixels', cmd: 'node tools/bd.ts v1 verify' },
  {
    job: 'web',
    name: 'MPE parser (web) ≡ shared MIDI streams (PLUGIN-0004)',
    cmd: 'node tests/mpe/run.ts',
  },
  {
    job: 'web',
    name: 'wasm + web + glossary build',
    cmd: 'pnpm site:build',
  },
  // After the web build: the plugin's compile database (for clang-tidy) needs web/dist.
  {
    job: 'checks',
    name: 'lint: tsc, Prettier, ESLint, rustfmt, clippy, clang-format, clang-tidy, comments (CHG-0045)',
    cmd: 'node tools/bd.ts lint setup && node tools/bd.ts lint',
  },
  {
    job: 'web',
    name: 'web smoke test',
    cmd: 'node tests/e2e/library-smoke.ts',
    when: () => existsSync('web/dist/library.html'),
    skipReason: 'no web build',
  },
  {
    job: 'web',
    name: 'static glossary, SEO and responsive layout',
    cmd: 'pnpm test:glossary',
    when: () => existsSync('web/dist/sitemap.xml'),
    skipReason: 'no site build',
  },
  {
    job: 'web',
    name: 'stage black-box test',
    cmd: 'node tests/e2e/stage-e2e.ts',
    when: () => existsSync('web/dist/index.html'),
    skipReason: 'no web build',
  },
  {
    job: 'web',
    name: 'build a patch and hear it',
    cmd: 'node tests/e2e/build-and-hear.ts',
    when: () => existsSync('web/dist/index.html'),
    skipReason: 'no web build',
  },
  {
    job: 'web',
    name: 'UI regression tests (bugs found in review)',
    cmd: 'node tests/e2e/ui-regressions.ts',
    when: () => existsSync('web/dist/index.html'),
    skipReason: 'no web build',
  },
  {
    job: 'web',
    name: 'post-2.0 blocks (SCOPE-0005)',
    cmd: 'node tests/e2e/new-blocks.ts',
    when: () => existsSync('web/dist/index.html'),
    skipReason: 'no web build',
  },
  {
    job: 'server',
    name: 'feedback panel + isolated support backend',
    cmd: 'node tests/e2e/support.ts',
    when: () => existsSync('web/dist/index.html'),
    skipReason: 'no web build',
  },
  {
    job: 'server',
    name: 'feedback under a base path',
    cmd: 'node tests/e2e/support.ts --based',
    when: () => existsSync('web/dist/index.html'),
    skipReason: 'no web build',
  },
  {
    job: 'server',
    name: 'sharing backend + embeds',
    cmd: 'node tests/e2e/sharing.ts',
    when: () =>
      existsSync('web/dist/index.html') && existsSync('server/node_modules/.bin/wrangler'),
    skipReason: 'no web build or server deps',
  },
  {
    job: 'server',
    name: 'sharing under /blokdust, as deployed',
    cmd: 'node tests/e2e/sharing.ts --base',
    when: () =>
      existsSync('web/dist/index.html') && existsSync('server/node_modules/.bin/wrangler'),
    skipReason: 'no web build or server deps',
  },
  {
    job: 'web',
    name: 'v1 UI states ≡ v1 (bd ui diff)',
    cmd: 'node tools/bd.ts ui diff',
    when: () => existsSync('web/dist/index.html') && existsSync('.cache/v1/dist/index.html'),
    skipReason: 'no web build or v1 not fetched',
  },
  {
    job: 'web',
    name: 'v2 stage ≡ v1 pixels (visual diff)',
    cmd: 'node tools/bd.ts visual diff --full',
    when: () => existsSync('web/dist/visual.html'),
    skipReason: 'no web build',
  },
  {
    job: 'web',
    name: 'AudioWorklet ≡ native (browser)',
    cmd: 'node tests/e2e/worklet-golden.ts',
    when: () => existsSync('web/dist/golden.html'),
    skipReason: 'no web build',
  },
  {
    job: 'engine',
    name: 'engine (cargo test)',
    cmd: 'cd engine && cargo test --locked --workspace',
  },
  ...['dev', 'release', 'asan'].map((p) => ({
    job: 'engine',
    name: `engine through its C++ headers, ${p}`,
    cmd: `cmake --preset ${p} >/dev/null && cmake --build --preset ${p} -j 8 && ctest --preset ${p}`,
  })),
  {
    job: 'engine',
    name: 'engine rtsan: no allocation, lock or block on the audio thread (CHG-0045)',
    cmd: `BLOKDUST_LLVM=${upstreamLlvm()} sh -c 'cmake --preset rtsan >/dev/null && cmake --build --preset rtsan -j 8 && ctest --preset rtsan'`,
    when: () => upstreamLlvm() !== '',
    skipReason:
      'no upstream LLVM with RealtimeSanitizer (brew install llvm@22, or set BLOKDUST_LLVM)',
  },
  {
    job: 'miri',
    name: 'engine boundary under Miri: aliasing, data races and lifetimes as a host calls it',
    cmd: 'cd engine && CARGO_TARGET_DIR=../build/cargo-miri cargo +nightly miri test --locked -p blokdust-native',
    when: hasMiri,
    skipReason:
      'no Miri (rustup toolchain install nightly --profile minimal --component miri,rust-src)',
  },
  {
    job: 'golden',
    name: 'golden renders (release)',
    cmd: 'node tools/bd.ts render --check --configs release,dev',
    when: () => existsSync('tools/render/index.ts'),
  },
  {
    job: 'parity',
    name: 'engine ≡ the one this branch started from (random patches)',
    cmd: `node tools/bd.ts parity check --native-only --ref ${mergeBase}`,
    when: () => mergeBase !== '' && engineChanged() && !changesBehaviour(),
    skipReason:
      'engine unchanged since origin/main, no origin/main, or a commit says `behaviour-change:`',
  },
  {
    job: 'audio',
    name: 'sounds-like-v1 harness self-test (SPEC-AUDIO-V1-PARITY R4)',
    cmd: 'node tools/bd.ts audio selftest',
  },
  {
    job: 'audio',
    name: 'v2 engine sounds like v1 (bd audio compare)',
    cmd: 'node tools/bd.ts wasm build && node tools/bd.ts audio compare',
  },
  {
    job: 'wasm',
    name: 'engine WASM ≡ native (Node)',
    cmd: 'node tools/bd.ts wasm test',
  },
  {
    job: 'plugin',
    name: 'plugin build + pluginval + host render ≡ native',
    cmd: 'node tools/bd.ts plugin test',
    when: () => process.platform === 'darwin',
    skipReason: 'plugin job runs on macOS only for now',
  },
  {
    job: 'ios',
    name: 'iPad app + AUv3 in the Simulator: output-only audio, host render ≡ native',
    cmd: 'node tools/bd.ts plugin ios test',
    when: iosSim,
    skipReason: 'no iOS Simulator runtime (macOS with Xcode only)',
  },
];

const args = process.argv.slice(2);
const only = args.includes('--only') ? args[args.indexOf('--only') + 1].split(',') : null;
if (args.includes('--windows')) {
  const vmUp = () =>
    !!setting('BLOKDUST_VM_DIR') && existsSync(`${setting('BLOKDUST_VM_DIR')}/win11.qcow2`);
  steps.push({
    job: 'windows',
    name: 'engine on Windows (MSVC x64) ≡ macOS golden',
    cmd: 'node tools/bd.ts win engine',
    when: vmUp,
    skipReason: 'no externally configured Windows VM',
  });
  steps.push({
    job: 'windows',
    name: 'plugin on Windows: VST3, pluginval, REAPER',
    cmd: 'node tools/bd.ts win plugin',
    when: vmUp,
    skipReason: 'no externally configured Windows VM',
  });
}
if (args.includes('--linux'))
  steps.push({
    job: 'linux',
    name: 'engine on Linux (Docker, gcc + Rust)',
    when: dockerUp,
    skipReason: 'Docker daemon not running',
    cmd: 'docker run --rm -v "$PWD":/src -w /src -e CARGO_HOME=/tmp/cargo rust:1.97 bash -c "apt-get update -qq && apt-get install -y -qq cmake >/dev/null && cmake -S . -B /tmp/b -DCMAKE_BUILD_TYPE=Release && cmake --build /tmp/b -j 8 && ctest --test-dir /tmp/b --output-on-failure"',
  });

const results: {
  job: string;
  name: string;
  status: 'pass' | 'fail' | 'skip';
  seconds?: number;
  reason?: string;
}[] = [];
for (const step of steps) {
  if (only && !only.includes(step.job)) continue;
  if (step.when && !step.when()) {
    results.push({
      job: step.job,
      name: step.name,
      status: 'skip',
      reason: step.skipReason ?? 'not applicable',
    });
    continue;
  }
  console.error(`\n▶ [${step.job}] ${step.name}`);
  const t0 = Date.now();
  const result = spawnSync('sh', ['-c', step.cmd], { stdio: ['ignore', 'inherit', 'inherit'] });
  results.push({
    job: step.job,
    name: step.name,
    status: result.status === 0 ? 'pass' : 'fail',
    seconds: Math.round((Date.now() - t0) / 100) / 10,
  });
}
console.error(
  '\n' +
    results
      .map(
        (result) =>
          `${result.status === 'pass' ? '✓' : result.status === 'skip' ? '–' : '✗'} [${result.job}] ${result.name}${result.seconds !== undefined ? ` (${result.seconds}s)` : ''}${result.reason ? ` — ${result.reason}` : ''}`,
      )
      .join('\n'),
);
console.log(
  JSON.stringify({
    passed: results.filter((result) => result.status === 'pass').length,
    failed: results.filter((result) => result.status === 'fail').length,
    skipped: results.filter((result) => result.status === 'skip').length,
  }),
);
if (results.some((result) => result.status === 'fail')) process.exit(1);
