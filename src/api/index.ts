import { isTauriEnv } from '../lib/windowBridge';
import { mockCoreApi } from './mockCoreApi';
import { tauriCoreApi } from './tauriCoreApi';
import type { CoreAdapter } from './coreAdapter';

export function getCoreAdapter(): CoreAdapter {
  return isTauriEnv() ? tauriCoreApi : mockCoreApi;
}

export { mockCoreApi, tauriCoreApi };
export * from './coreAdapter';
