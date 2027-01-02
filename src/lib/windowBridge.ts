import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow, LogicalSize } from '@tauri-apps/api/window';
import type { SidecarStatusPayload } from '../api/coreAdapter';

export type WindowMode = 'compact' | 'pro' | 'mini';

interface AndroidBridgeNative {
  call(reqId: string, method: string, argsJson: string): void;
  haptic?: () => void;
}

declare global {
  interface Window {
    AndroidBridge?: AndroidBridgeNative;
    __aetherAndroidResolve?: (reqId: string | number, ok: boolean, payloadJson: string) => void;
    __aetherAndroidEvent?: (eventName: string, payloadJson: string) => void;
  }
}

interface PendingAndroidCall {
  resolve: (value: unknown) => void;
  reject: (reason?: unknown) => void;
  timer: number;
}

const pendingAndroidCalls = new Map<string, PendingAndroidCall>();
let androidReqSeq = 0;

function parseAndroidPayload(payloadJson: string): unknown {
  if (!payloadJson) return undefined;
  try {
    return JSON.parse(payloadJson) as unknown;
  } catch {
    return payloadJson;
  }
}

function ensureAndroidResolveHook(): void {
  if (typeof window === 'undefined') return;
  if (window.__aetherAndroidResolve) return;
  window.__aetherAndroidResolve = (reqId, ok, payloadJson) => {
    const key = String(reqId);
    const pending = pendingAndroidCalls.get(key);
    if (!pending) return;
    pendingAndroidCalls.delete(key);
    window.clearTimeout(pending.timer);
    const parsed = parseAndroidPayload(payloadJson);
    if (ok) {
      pending.resolve(parsed);
    } else {
      const msg =
        typeof parsed === 'string'
          ? parsed
          : parsed && typeof parsed === 'object' && 'error' in parsed && typeof (parsed as { error?: unknown }).error === 'string'
            ? (parsed as { error: string }).error
            : parsed && typeof parsed === 'object' && 'message' in parsed && typeof (parsed as { message?: unknown }).message === 'string'
              ? (parsed as { message: string }).message
              : 'Android bridge call failed';
      pending.reject(new Error(msg));
    }
  };
}

export function isTauriEnv(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function isAndroidEnv(): boolean {
  return typeof window !== 'undefined' && 'AndroidBridge' in window;
}

export function androidCall<T>(method: string, args?: unknown, timeoutMs = 45_000): Promise<T> {
  if (!isAndroidEnv() || !window.AndroidBridge) {
    return Promise.reject(new Error(`AndroidBridge unavailable for ${method}`));
  }
  ensureAndroidResolveHook();
  const reqId = String(++androidReqSeq);
  let argsJson = '{}';
  try {
    argsJson = JSON.stringify(args ?? {});
  } catch (err) {
    return Promise.reject(err);
  }

  return new Promise<T>((resolve, reject) => {
    const timer = window.setTimeout(() => {
      pendingAndroidCalls.delete(reqId);
      reject(new Error(`Android bridge call timed out: ${method}`));
    }, timeoutMs);

    pendingAndroidCalls.set(reqId, {
      resolve: resolve as (value: unknown) => void,
      reject,
      timer,
    });

    try {
      window.AndroidBridge!.call(reqId, method, argsJson);
    } catch (err) {
      pendingAndroidCalls.delete(reqId);
      window.clearTimeout(timer);
      reject(err);
    }
  });
}

export function androidHaptic(): void {
  if (!isAndroidEnv()) return;
  try {
    if (typeof window.AndroidBridge?.haptic === 'function') {
      window.AndroidBridge.haptic();
      return;
    }
    if (typeof navigator !== 'undefined' && typeof navigator.vibrate === 'function') {
      navigator.vibrate(10);
    }
  } catch {
    // Ignore haptic errors on unsupported devices
  }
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

export async function isWindowMaximized(): Promise<boolean> {
  if (!isTauriEnv()) return false;
  try {
    return await getCurrentWindow().isMaximized();
  } catch {
    return false;
  }
}

export async function toggleWindowMaximize(): Promise<boolean> {
  if (!isTauriEnv()) return false;
  try {
    const win = getCurrentWindow();
    await win.toggleMaximize();
    return await win.isMaximized();
  } catch (err) {
    console.warn('[Aether] Failed to toggle window maximize:', err);
    return false;
  }
}

export async function resizeWindowForScale(uiScale: number): Promise<void> {
  if (!isTauriEnv() || isAndroidEnv()) return;
  const clampedScale = Math.max(0.85, Math.min(1.5, Number.isFinite(uiScale) ? uiScale : 1));
  try {
    const win = getCurrentWindow();
    if (await win.isMaximized()) return;

    const [physicalSize, scaleFactor] = await Promise.all([
      win.innerSize(),
      win.scaleFactor(),
    ]);
    const logicalW = physicalSize.width / (scaleFactor || 1);
    const logicalH = physicalSize.height / (scaleFactor || 1);

    // Skip resizing when in mini pill mode (280x44)
    if (logicalH < 120) return;

    const isPro = logicalW >= 600;
    const baseW = isPro ? 980 : 380;
    const baseH = 580;

    await win.setSize(
      new LogicalSize(Math.round(baseW * clampedScale), Math.round(baseH * clampedScale)),
    );
  } catch (err) {
    console.warn('[Aether] Failed to auto-resize window for UI scale:', err);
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

export interface RunningAppDto {
  name: string;
  exe: string;
  path: string;
  running?: boolean;
}

export interface IpDiagnosticsDto {
  directIp: string | null;
  directCountry: string | null;
  proxyIp: string | null;
  proxyCountry: string | null;
  proxyIsp: string | null;
  dnsLeakWarning: boolean;
  latencyMs: number | null;
  error: string | null;
}

export interface SpeedtestResultDto {
  downloadMbps: number;
  bytesDownloaded: number;
  durationMs: number;
  latencyMs: number;
}

export interface SubscriptionUserInfoDto {
  uploadBytes: number;
  downloadBytes: number;
  totalBytes: number;
  expireUnix: number | null;
}

export async function getAutostart(): Promise<boolean> {
  if (!isTauriEnv()) return false;
  try {
    return await invoke<boolean>('get_autostart');
  } catch {
    return false;
  }
}

export async function setAutostart(
  enabled: boolean,
  startMinimized: boolean,
): Promise<void> {
  if (!isTauriEnv()) return;
  await invoke('set_autostart', { enabled, startMinimized });
}

export async function getCurrentWifiSsid(): Promise<string | null> {
  if (!isTauriEnv()) return null;
  try {
    return await invoke<string | null>('get_current_wifi_ssid');
  } catch {
    return null;
  }
}

export async function listRunningApps(): Promise<RunningAppDto[]> {
  if (!isTauriEnv()) {
    return [
      { name: 'Brave Browser', exe: 'brave.exe', path: 'C:\\Program Files\\Brave\\brave.exe', running: true },
      { name: 'Discord', exe: 'Discord.exe', path: 'C:\\Users\\AppData\\Discord.exe', running: true },
      { name: 'Telegram', exe: 'Telegram.exe', path: 'C:\\Users\\AppData\\Telegram.exe', running: false },
      { name: 'Steam', exe: 'steam.exe', path: 'C:\\Program Files (x86)\\Steam\\steam.exe', running: false },
    ];
  }
  return invoke<RunningAppDto[]>('list_running_apps');
}

export async function checkIpDiagnostics(): Promise<IpDiagnosticsDto> {
  if (isAndroidEnv()) {
    return androidCall<IpDiagnosticsDto>('checkIpDiagnostics');
  }
  if (!isTauriEnv()) {
    return {
      directIp: '91.234.62.210',
      directCountry: 'Russia',
      proxyIp: '212.113.112.123',
      proxyCountry: 'Germany',
      proxyIsp: 'Frankfurt Datacenter',
      dnsLeakWarning: false,
      latencyMs: 24,
      error: null,
    };
  }
  return invoke<IpDiagnosticsDto>('check_ip_diagnostics');
}

export async function runQuickSpeedtest(): Promise<SpeedtestResultDto> {
  if (isAndroidEnv()) {
    return androidCall<SpeedtestResultDto>('runQuickSpeedtest');
  }
  if (!isTauriEnv()) {
    await new Promise((r) => setTimeout(r, 800));
    return {
      downloadMbps: 184.6,
      bytesDownloaded: 5_000_000,
      durationMs: 217,
      latencyMs: 28,
    };
  }
  return invoke<SpeedtestResultDto>('run_quick_speedtest');
}

export async function fetchSubscriptionInfo(
  url: string,
): Promise<SubscriptionUserInfoDto | null> {
  if (isAndroidEnv()) {
    try {
      return await androidCall<SubscriptionUserInfoDto | null>('fetchSubscriptionInfo', { url });
    } catch {
      return null;
    }
  }
  if (!isTauriEnv()) {
    return {
      uploadBytes: 12_400_000_000,
      downloadBytes: 129_600_000_000,
      totalBytes: 500_000_000_000,
      expireUnix: Math.floor(Date.now() / 1000) + 18 * 86400,
    };
  }
  try {
    return await invoke<SubscriptionUserInfoDto>('fetch_subscription_info', { url });
  } catch {
    return null;
  }
}

export async function updateTrayState(
  state: 'connected' | 'connecting' | 'error' | 'paused' | 'disconnected',
  tooltip: string,
): Promise<void> {
  if (!isTauriEnv()) return;
  try {
    await invoke('update_tray_state', { state, tooltip });
  } catch {
    // Ignore tray update errors on unsupported shells
  }
}
