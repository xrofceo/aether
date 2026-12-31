import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { SidecarStatusPayload } from '../api/throneAdapter';

export type WindowMode = 'compact' | 'pro';

export function isTauriEnv(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function setNativeWindowMode(mode: WindowMode): Promise<void> {
  if (!isTauriEnv()) return;
  try {
    await invoke('set_window_mode', { mode });
  } catch (err) {
    console.warn('[Aether] Failed to resize native window:', err);
  }
}

export async function minimizeNativeWindow(): Promise<void> {
  if (!isTauriEnv()) return;
  try {
    await getCurrentWindow().minimize();
  } catch (err) {
    console.warn('[Aether] Failed to minimize window:', err);
  }
}

export async function closeNativeWindow(): Promise<void> {
  if (!isTauriEnv()) return;
  try {
    await invoke('hide_to_tray');
    return;
  } catch {
    // Fallback to native window hide/close if command unavailable.
  }

  try {
    const win = getCurrentWindow();
    await win.hide();
  } catch {
    try {
      await getCurrentWindow().close();
    } catch (err) {
      console.warn('[Aether] Failed to close window:', err);
    }
  }
}

export async function checkIsElevated(): Promise<boolean> {
  if (!isTauriEnv()) return false;
  try {
    return await invoke<boolean>('is_elevated');
  } catch (err) {
    console.warn('[Aether] Failed to check elevation status:', err);
    return false;
  }
}

export async function relaunchAsAdmin(): Promise<void> {
  if (!isTauriEnv()) return;
  await invoke('relaunch_as_admin');
}

export async function getSidecarStatus(): Promise<SidecarStatusPayload | null> {
  if (!isTauriEnv()) return null;
  try {
    return await invoke<SidecarStatusPayload>('get_sidecar_status');
  } catch (err) {
    console.warn('[Aether] Failed to fetch sidecar status:', err);
    return null;
  }
}

export async function listenEvent<T>(
  event: string,
  handler: (payload: T) => void,
): Promise<() => void> {
  if (!isTauriEnv()) {
    return () => {};
  }
  return listen<T>(event, (evt) => {
    handler(evt.payload);
  });
}

export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string | null;
  updateAvailable: boolean;
  tagName: string | null;
  releaseUrl: string;
  releaseNotes: string | null;
  assetName: string | null;
  downloadUrl: string | null;
  assetSizeBytes: number | null;
  sha256: string | null;
  statusMessage: string | null;
}

export interface UpdateProgress {
  stage: 'downloading' | 'verifying' | 'installing' | 'error';
  downloadedBytes: number;
  totalBytes: number;
  percent: number;
  message: string;
}

export async function checkForUpdates(): Promise<UpdateInfo> {
  if (!isTauriEnv()) {
    return {
      currentVersion: '0.1.0',
      latestVersion: null,
      updateAvailable: false,
      tagName: null,
      releaseUrl: 'https://github.com/xrofceo/aether/releases',
      releaseNotes: null,
      assetName: null,
      downloadUrl: null,
      assetSizeBytes: null,
      sha256: null,
      statusMessage: 'Browser preview mode',
    };
  }
  return invoke<UpdateInfo>('check_for_updates');
}

export async function downloadAndInstallUpdate(): Promise<void> {
  if (!isTauriEnv()) return;
  await invoke('download_and_install_update');
}
