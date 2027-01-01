import { isAndroidEnv, isTauriEnv } from '../lib/windowBridge';
import { androidCoreApi } from './androidCoreApi';
import { mockCoreApi } from './mockCoreApi';
import { tauriCoreApi } from './tauriCoreApi';
import type { CoreAdapter } from './coreAdapter';

export function getCoreAdapter(): CoreAdapter {
  if (isAndroidEnv()) return androidCoreApi;
  return isTauriEnv() ? tauriCoreApi : mockCoreApi;
}

export { androidCoreApi, mockCoreApi, tauriCoreApi };
export * from './coreAdapter';
