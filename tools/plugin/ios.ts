// bd plugin ios — the iOS app and its AUv3s in the iPad and iPhone Simulators.
//   pnpm bd plugin ios build   web bundle (if missing) + BlokDust.app with the AUv3 inside (`plugin-ios-sim` preset,
//                              Xcode generator) + the test host app (plugin/tests/ios-host)
//   pnpm bd plugin ios test    build, then on an iPad and an iPhone Simulator in turn: boot it, install both apps, and let the test host load the AUv3 out
//                              of process like AUM: golden fixtures must hash exactly like the native engine, state must
//                              round-trip, and the editor's page must report bd_ready with the patch's blocks.
//                              First the app itself (task 4): installed fresh, it must start output-only audio with no
//                              microphone entry, show the first-launch patch, save it when sent to the background, and
//                              restore it on the next launch. A patch put in the App Group's Patches folder must be
//                              seen by both the app and the extension (task 5: one folder shared by both), and a patch
//                              from another machine must find its sample there by name and render like native (task 6).
//                              BlokDust FX, the app's second extension, renders its fixture with input ≡ golden (task 9).
//   --no-build                 test the existing build
//   --ipad | --iphone          test on that family only; device and log use it (default iPad)
//   pnpm bd plugin ios device|log   a real iPad or iPhone: tools/plugin/ios-device.ts
//   pnpm bd plugin ios archive      the App Store build: tools/plugin/ios-release.ts
// Simulators are picked by name: BLOKDUST_IOS_SIMULATOR (local config) or the first
// "iPad Pro 11-inch", and BLOKDUST_IPHONE_SIMULATOR or the first "iPhone 17" (made from its
// device type when there is none).
import { iosDevice, iosLog } from './ios-device.ts';
import { iosArchive } from './ios-release.ts';
import { type Family, FAMILIES, iosBuild } from './ios-build.ts';
import { iosTest } from './ios-test.ts';

/** `bd plugin ios <command> …` */
export function iosCommand(args: string[]): void {
  const [command, ...rest] = args;
  const noBuild = rest.includes('--no-build');
  const only = FAMILIES.filter((family) => rest.includes(`--${family}`));
  const one: Family = only[0] ?? 'ipad';
  if (command === 'build') iosBuild();
  else if (command === 'test') iosTest(noBuild, only.length ? only : FAMILIES);
  else if (command === 'device') iosDevice(noBuild, one);
  else if (command === 'log') iosLog(one);
  else if (command === 'archive') iosArchive(rest);
  else
    throw new Error(
      'usage: bd plugin ios build | test [--no-build] [--ipad|--iphone] | device [--no-build] [--iphone] | log [--iphone] | archive [--build N] [--upload]',
    );
}
