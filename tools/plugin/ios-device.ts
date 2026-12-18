// bd plugin ios device|log — the iOS app on the owner's real iPad or iPhone.
//   pnpm bd plugin ios device [--iphone]   build for the device with automatic signing (team BLOKDUST_APPLE_TEAM_ID;
//                              Xcode creates the app IDs, the App Group and profiles: needs an Apple account in Xcode →
//                              Settings → Accounts), then install on the connected iPad (BLOKDUST_IOS_DEVICE: a name or
//                              identifier, else the first paired iPad) or, with --iphone, iPhone (BLOKDUST_IPHONE_DEVICE,
//                              else the first paired iPhone).
//   pnpm bd plugin ios log [--iphone]   the plugin's log from that device.
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync } from 'node:fs';
import { resolve } from 'node:path';
import { configEnvironment, requiredSetting, setting } from '../lib/local-config.ts';
import { APP_ID, OUT, must, run } from './ios-shared.ts';
import type { Family } from './ios-build.ts';
import { webBuildFor } from './web.ts';

const DEVICE_APP = 'build/plugin-ios/plugin/BlokDust_artefacts/Release/Standalone/BlokDust.app';

interface Device {
  identifier: string;
  deviceProperties: { name: string };
  hardwareProperties: { deviceType?: string; productType?: string; udid?: string };
  connectionProperties: { pairingState?: string };
}

const KINDS: Record<Family, { setting: string; type: string }> = {
  ipad: { setting: 'BLOKDUST_IOS_DEVICE', type: 'iPad' },
  iphone: { setting: 'BLOKDUST_IPHONE_DEVICE', type: 'iPhone' },
};

/** The paired device of the family: its setting (name or identifier), or the first one. */
function findDevice(family: Family): Device {
  const kind = KINDS[family];
  const tmp = resolve(OUT, 'devices.json');
  mkdirSync(OUT, { recursive: true });
  must(
    run('xcrun', ['devicectl', 'list', 'devices', '--json-output', tmp], true),
    'devicectl list',
  );
  const devices = (JSON.parse(readFileSync(tmp, 'utf8')).result.devices as Device[]).filter(
    (device) => device.connectionProperties.pairingState === 'paired',
  );
  const want = setting(kind.setting);
  const found = want
    ? devices.find((device) => device.identifier === want || device.deviceProperties.name === want)
    : devices.find(
        (device) =>
          device.hardwareProperties.deviceType === kind.type ||
          (device.hardwareProperties.productType ?? '').startsWith(kind.type),
      );
  if (!found)
    throw new Error(
      `no paired ${kind.type}: connect it (USB or the same network), trust this Mac, and enable Developer Mode on it`,
    );
  return found;
}

/** The plugin's log from the device, to stdout as JSON lines. The app and its extensions write it to the App Group
 * (WebViewDrops.mm), which devicectl cannot read; the app copies it into its own container each time it opens. */
export function iosLog(family: Family): void {
  const device = findDevice(family);
  const dest = resolve(OUT, `${family}-log`);
  mkdirSync(dest, { recursive: true });
  const lines: string[] = [];
  for (const name of ['blokdust.old.log', 'blokdust.log']) {
    const out = resolve(dest, name);
    rmSync(out, { force: true });
    run(
      'xcrun',
      [
        'devicectl',
        'device',
        'copy',
        'from',
        '--device',
        device.identifier,
        '--domain-type',
        'appDataContainer',
        '--domain-identifier',
        APP_ID,
        '--source',
        `Library/Logs/${name}`,
        '--destination',
        out,
      ],
      true,
    );
    if (existsSync(out)) lines.push(...readFileSync(out, 'utf8').split('\n').filter(Boolean));
  }
  if (!lines.length)
    throw new Error(
      "no log yet: open the BlokDust app on the device (it copies the plugin's log where this can read it)",
    );
  console.log(
    JSON.stringify({ ok: true, device: device.deviceProperties.name, lines: lines.slice(-300) }),
  );
}

/** Build for the device (signed by Xcode for the team in local config) and install it there. */
export function iosDevice(noBuild: boolean, family: Family): void {
  if (process.platform !== 'darwin') throw new Error('the iOS build needs macOS with Xcode');
  // Find the device first: Xcode adds a device to the team's profile only when it builds for that device.
  const device = findDevice(family);
  if (!noBuild) {
    requiredSetting('BLOKDUST_APPLE_TEAM_ID');
    const env = configEnvironment();
    webBuildFor('staging'); // the owner reviews against staging
    // The sites whose passkeys the app may use (SHARING-0011): the live site and the review site (local config).
    env.BLOKDUST_WEBCREDENTIALS = ['BLOKDUST_PRODUCTION_PUBLIC_URL', 'BLOKDUST_STAGING_PUBLIC_URL']
      .map((k) => setting(k))
      .filter(Boolean)
      .map((address) => new URL(address).hostname)
      .join(';');
    // Once the App ID has Sign in with Apple and Associated Domains (the developer portal, or Xcode
    // signed in to the team): BLOKDUST_IOS_NATIVE_SIGN_IN=1 in local config builds them in.
    env.BLOKDUST_IOS_NATIVE_SIGN_IN = setting('BLOKDUST_IOS_NATIVE_SIGN_IN', '0');
    must(
      spawnSync('cmake', ['--preset', 'plugin-ios'], {
        stdio: ['ignore', 'inherit', 'inherit'],
        env,
      }),
      'configure (plugin-ios)',
    );
    // xcodebuild with the CMake-generated scheme and this device as the destination, so automatic signing registers it
    // in the team's profile (a plain target build signs for whatever devices the profile already lists).
    const destination = device.hardwareProperties.udid
      ? `id=${device.hardwareProperties.udid}`
      : 'generic/platform=iOS';
    const b = spawnSync(
      'xcodebuild',
      [
        '-project',
        'build/plugin-ios/blokdust.xcodeproj',
        '-scheme',
        'BlokDust_Standalone',
        '-configuration',
        'Release',
        '-destination',
        destination,
        '-quiet',
        '-allowProvisioningUpdates',
        '-allowProvisioningDeviceRegistration',
        'build',
      ],
      { encoding: 'utf8', env, maxBuffer: 64 << 20 },
    );
    if (b.status !== 0) {
      const out = `${b.stdout}\n${b.stderr}`;
      const errors = [
        ...new Set(out.split('\n').filter((line) => /error:|BUILD FAILED/.test(line))),
      ]
        .slice(0, 20)
        .join('\n');
      const account =
        /No Accounts|No Account for Team|No profiles for|App Groups capability|requires a provisioning profile|Signing for .* requires a development team/.test(
          out,
        )
          ? '\nXcode could not sign: add the Apple account of the team in Xcode → Settings → Accounts, then run this again.'
          : '';
      const locked = /developer disk image could not be mounted|device is locked/i.test(out)
        ? '\nThe device was locked: unlock it, keep it awake, then run this again.'
        : '';
      throw new Error(`iOS device build failed:\n${errors}${account}${locked}`);
    }
  }
  if (!existsSync(DEVICE_APP))
    throw new Error(`missing ${DEVICE_APP}: run pnpm bd plugin ios device`);
  must(
    run('xcrun', [
      'devicectl',
      'device',
      'install',
      'app',
      '--device',
      device.identifier,
      DEVICE_APP,
    ]),
    `install on the ${KINDS[family].type}`,
  );
  console.log(
    JSON.stringify({ ok: true, installed: DEVICE_APP, device: device.deviceProperties.name }),
  );
}
