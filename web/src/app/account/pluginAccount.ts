// The plugins' account (SHARING-0012): a key the plugin keeps (bd_account / bd_accountSave).
import { nativeKey } from '../../../../shared/nativeKey.ts';
import { PLUGIN_SITE } from '../../patch/site.ts';
import type { AccountHost } from '../../v1ui/patches/hosts.ts';
import { appKey, setAppKey } from '../../account/appKey.ts';
import * as account from '../../account/client.ts';
import { pollDevice, startDevice } from '../../account/device.ts';
import { onFocusReturn } from '../focus.ts';
import { App } from '../../v1ui/shim.ts';
import { accountOwnedClear, juce, sessionFor, type JuceBackend } from '../boot/page.ts';
import { ios, standalone } from '../model/engineLink.ts';
import { setShareLink, shareLink } from '../model/unsavedChanges.ts';
import { accountSettings } from '../scene/hostParts.ts';
import { scene } from '../scene/scene.ts';
import { checkOwnDirty } from '../share/ownLink.ts';
import { emptyStage } from './afterDeletion.ts';
import { nativeSignIn } from './nativeSignIn.ts';
import * as sentToWebsite from './sentToWebsite.ts';

/** What this plugin calls itself on the website (from bd_account). */
export let pluginName = 'BlokDust';
/** It can open the user's browser (not an extension inside another iPad app). */
export let pluginBrowser = true;
/** It signs in through the system (the iPad app). */
export let pluginNative = false;

export function setPluginName(name: string): void {
  pluginName = name;
}
export function setPluginBrowser(canOpen: boolean): void {
  pluginBrowser = canOpen;
}
export function setPluginNative(native: boolean): void {
  pluginNative = native;
}

/** After signing in or out: whether this device may save over the open composition (R9). */
export function refreshOwnership(signedOut = false): void {
  if (signedOut) accountOwnedClear();
  App.SessionId = sessionFor(App.CompositionId);
  if (shareLink) setShareLink({ ...shareLink, owned: !!App.SessionId });
  checkOwnDirty();
}

const nothing = async () => {};

function clearAccount(key: string | null): void {
  sentToWebsite.forget();
  juce?.emitEvent('bd_accountClear', { key });
  setAppKey(null);
  refreshOwnership(true);
  scene.PatchesPanel.galleryKnown(null);
}

/** Signs out, and empties the stage, once the account sent to the website is deleted there. */
export async function finishWebsiteDeletion(): Promise<void> {
  const key = appKey(),
    id = sentToWebsite.accountId();
  if (!key || !id) return;
  const state = await account.signInState(id);
  if (state === null || state === 'in' || key !== appKey()) return;
  if (state === 'other') {
    sentToWebsite.forget();
    return;
  }
  if (state === 'deleted') emptyStage();
  clearAccount(key);
  await accountSettings().accountPage?.refresh();
}

export function pluginAccountHost(plugin: JuceBackend): AccountHost {
  onFocusReturn(() => void finishWebsiteDeletion());
  return {
    me: async (stats) =>
      appKey() ? account.me(stats) : { user: null, google: false, apple: false },
    signUp: nothing,
    signIn: nothing,
    google: () => {},
    apple: () => {},
    addPasskey: nothing,
    removeMethod: () => Promise.resolve(false),
    deleteAccount: async () => {
      if (!ios || !standalone) throw new Error('Open the iPad app to delete your account.');
      if (!nativeKey(appKey())) {
        const id = accountSettings().accountPage?.Account?.id;
        if (id) sentToWebsite.remember(id);
        plugin.emitEvent('bd_openUrl', { url: new URL('?account=manage', PLUGIN_SITE).href });
        return false;
      }
      const key = appKey();
      const removeFromApple = await account.deleteAccount();
      clearAccount(key);
      emptyStage();
      return removeFromApple;
    },
    setHandle: async (handle) => {
      await account.setHandle(handle);
    },
    signOut: async () => {
      // Its key goes on the server too (offline: it is forgotten here anyway).
      const key = appKey();
      await account.signOut(false).catch(() => {});
      clearAccount(key);
    },
    cancelled: (error) => (error as Error).name === 'AbortError',
    plugin: {
      get deletion() {
        if (!ios || !standalone) return null;
        return nativeKey(appKey()) ? ('app' as const) : ('website' as const);
      },
      get canOpenBrowser() {
        return pluginBrowser;
      },
      start: () => startDevice(pluginName),
      poll: (code) => pollDevice(code),
      open: (url) => {
        plugin.emitEvent('bd_openUrl', { url });
      },
      // Back to the stage, whose corner says who; a new account names itself first.
      keep: (key, handle) => {
        sentToWebsite.forget();
        setAppKey(key);
        plugin.emitEvent('bd_accountSave', { key, handle: handle ?? '' });
        refreshOwnership();
        if (handle) scene.SettingsPanel.ClosePanel();
      },
      get native() {
        return pluginNative ? nativeSignIn : undefined;
      },
    },
  };
}
