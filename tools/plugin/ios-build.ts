// bd plugin ios build: the app with its AUv3 (`plugin-ios-sim` preset) and the test host app,
// and the iPad and iPhone Simulators they run in.
import { cpSync, existsSync, mkdirSync, rmSync } from 'node:fs';
import { setting } from '../lib/local-config.ts';
import { must, run } from './ios-shared.ts';
import { APP, APPEX, HOST_APP } from './ios-paths.ts';

const ENGINE_LIBRARY = 'build/cargo/aarch64-apple-ios-sim/release/libblokdust_native.a';

export function iosBuild(): void {
  if (process.platform !== 'darwin') throw new Error('the iOS build needs macOS with Xcode');
  if (!existsSync('web/dist/index.html')) must(run('pnpm', ['web:build']), 'web build');
  must(run('cmake', ['--preset', 'plugin-ios-sim']), 'configure (plugin-ios-sim)');
  // stderr kept quiet: Xcode prints every compile line; failures still show their errors.
  const b = run(
    'cmake',
    ['--build', '--preset', 'plugin-ios-sim', '--target', 'BlokDust_Standalone', '--', '-quiet'],
    true,
  );
  if (b.status !== 0) {
    const errors = `${b.stdout}\n${b.stderr}`
      .split('\n')
      .filter((line) => /error:|BUILD FAILED/.test(line));
    throw new Error(`iOS build failed:\n${[...new Set(errors)].slice(0, 30).join('\n')}`);
  }
  if (!existsSync(APPEX)) throw new Error(`no AUv3 inside the app: ${APPEX}`);
  // The test host: a plain UIKit app, compiled directly (no Xcode project), signed ad hoc for the Simulator.
  rmSync(HOST_APP, { recursive: true, force: true });
  mkdirSync(HOST_APP, { recursive: true });
  must(
    run(
      'xcrun',
      [
        '-sdk',
        'iphonesimulator',
        'clang++',
        '-std=c++20',
        '-fobjc-arc',
        '-O2',
        '-target',
        'arm64-apple-ios16.0-simulator',
        '-Iengine/include',
        'plugin/tests/ios-host/main.mm',
        ENGINE_LIBRARY,
        '-framework',
        'UIKit',
        '-framework',
        'AVFoundation',
        '-framework',
        'AudioToolbox',
        '-framework',
        'CoreAudioKit',
        '-o',
        `${HOST_APP}/BlokDustIOSHost`,
      ],
      true,
    ),
    'test host compile',
  );
  cpSync('plugin/tests/ios-host/Info.plist', `${HOST_APP}/Info.plist`);
  must(run('codesign', ['--force', '--sign', '-', HOST_APP], true), 'test host signing');
  console.error(`built ${APP} (AUv3 inside) and ${HOST_APP}`);
}

export type Family = 'ipad' | 'iphone';
export const FAMILIES: Family[] = ['ipad', 'iphone'];

const SIMULATORS: Record<Family, { setting: string; type: string; prefix: string }> = {
  ipad: { setting: 'BLOKDUST_IOS_SIMULATOR', type: 'iPad Pro 11-inch', prefix: 'iPad' },
  iphone: { setting: 'BLOKDUST_IPHONE_SIMULATOR', type: 'iPhone 17', prefix: 'iPhone' },
};

interface SimDevice {
  udid: string;
  name: string;
}

interface SimRuntime {
  identifier: string;
  platform?: string;
  isAvailable: boolean;
  supportedDeviceTypes?: { name: string; identifier: string }[];
}

const simctlJson = (args: string[]): unknown =>
  JSON.parse(must(run('xcrun', ['simctl', 'list', ...args, '-j'], true), 'simctl list').stdout);

function iosDevices(): SimDevice[] {
  const { devices } = simctlJson(['devices', 'available']) as {
    devices: Record<string, SimDevice[]>;
  };
  return Object.entries(devices)
    .filter(([runtime]) => runtime.includes('iOS'))
    .flatMap(([, list]) => list);
}

/** The Simulator the tests use: the one named in the family's setting, else the tests' own (they
 * erase BlokDust's data on it), made on the newest iOS runtime that supports the device type. */
export function simulator(family: Family = 'ipad'): SimDevice {
  const { setting: key, type: wanted, prefix } = SIMULATORS[family];
  const named = setting(key);
  const devices = iosDevices();
  if (named) {
    const found = devices.find((device) => device.name === named || device.udid === named);
    if (!found) throw new Error(`${key}: no available Simulator named ${named}`);
    return found;
  }
  const own = `BlokDust Test ${wanted}`;
  const existing = devices.find((device) => device.name === own);
  if (existing) return existing;
  const runtimes = (simctlJson(['runtimes']) as { runtimes: SimRuntime[] }).runtimes
    .filter((runtime) => runtime.isAvailable && runtime.platform === 'iOS')
    .reverse();
  for (const runtime of runtimes) {
    const types = runtime.supportedDeviceTypes ?? [];
    const type =
      types.find((candidate) => candidate.name === wanted) ??
      types.find((candidate) => candidate.name.startsWith(prefix));
    if (!type) continue;
    const made = run('xcrun', ['simctl', 'create', own, type.identifier, runtime.identifier], true);
    if (made.status === 0) return { udid: made.stdout.trim(), name: own };
  }
  throw new Error(
    `no ${prefix} Simulator available (Xcode → Settings → Components: install an iOS runtime)`,
  );
}
