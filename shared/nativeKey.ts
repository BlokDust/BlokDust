// Marks keys from native sign-in. A code-approved key is random after `bdk_`, so the length tells
// them apart even if it happens to start the same way.
export const NATIVE_PREFIX = 'bdk_native_';
export const nativeKey = (key: string | null): boolean =>
  !!key && key.startsWith(NATIVE_PREFIX) && key.length === NATIVE_PREFIX.length + 43;
