import { isTauriEnv } from '../lib/windowBridge';
import { mockThroneApi } from './mockThroneApi';
import { tauriThroneApi } from './tauriThroneApi';
import type { ThroneAdapter } from './throneAdapter';

export function getThroneAdapter(): ThroneAdapter {
  return isTauriEnv() ? tauriThroneApi : mockThroneApi;
}

export { mockThroneApi, tauriThroneApi };
export * from './throneAdapter';
