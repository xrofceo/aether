import { invoke } from '@tauri-apps/api/core';
import jsQR from 'jsqr';
import { decodeShareBundle, type AetherShareBundle } from './shareBundle';
import { isTauriEnv } from './windowBridge';

const SUB_PROTOCOLS = ['http://', 'https://'];
const NODE_PROTOCOLS = [
  'vless://',
  'vmess://',
  'trojan://',
  'ss://',
  'ssr://',
  'hy2://',
  'hysteria2://',
  'hysteria://',
  'tuic://',
  'wg://',
  'wireguard://',
  'naive+',
  'socks://',
  'socks5://',
];

export type ParsedQrPayload =
  | { kind: 'bundle'; bundle: AetherShareBundle }
  | { kind: 'subscription'; url: string; name: string }
  | { kind: 'profile'; uri: string }
  | { kind: 'unknown'; raw: string };

export function deriveSubscriptionName(url: string): string {
  try {
    const parsed = new URL(url);
    const host = parsed.hostname.replace(/^www\./i, '');
    return host || 'Subscription';
  } catch {
    return 'Subscription';
  }
}

export function parseQrPayload(raw: string): ParsedQrPayload {
  const trimmed = raw.trim();
  const lower = trimmed.toLowerCase();

  // Handle aether-share://v1.<payload> friend bundles (node/sub + routing rules)
  const bundle = decodeShareBundle(trimmed);
  if (bundle) {
    return { kind: 'bundle', bundle };
  }

  // Handle aether:// deep-link wrappers if present
  if (lower.startsWith('aether://')) {
    try {
      const parsed = new URL(trimmed);
      const nestedUrl = parsed.searchParams.get('url') ?? parsed.searchParams.get('uri');
      if (nestedUrl) {
        return parseQrPayload(nestedUrl);
      }
    } catch {
      // Fall through
    }
  }

  // Handle sub://base64 subscription links
  if (lower.startsWith('sub://')) {
    const b64 = trimmed.slice(6).replace(/-/g, '+').replace(/_/g, '/');
    try {
      const decoded = atob(b64).trim();
      if (SUB_PROTOCOLS.some((p) => decoded.toLowerCase().startsWith(p))) {
        return {
          kind: 'subscription',
          url: decoded,
          name: deriveSubscriptionName(decoded),
        };
      }
    } catch {
      // Ignore malformed base64
    }
  }

  if (SUB_PROTOCOLS.some((p) => lower.startsWith(p))) {
    return {
      kind: 'subscription',
      url: trimmed,
      name: deriveSubscriptionName(trimmed),
    };
  }

  if (NODE_PROTOCOLS.some((p) => lower.startsWith(p))) {
    return { kind: 'profile', uri: trimmed };
  }

  return { kind: 'unknown', raw: trimmed };
}

function scanRgbaSlice(
  src: Uint8ClampedArray,
  srcW: number,
  srcH: number,
  x0: number,
  y0: number,
  tileW: number,
  tileH: number,
): string | null {
  const clampedX = Math.max(0, Math.min(srcW - 1, Math.floor(x0)));
  const clampedY = Math.max(0, Math.min(srcH - 1, Math.floor(y0)));
  const w = Math.max(1, Math.min(srcW - clampedX, Math.floor(tileW)));
  const h = Math.max(1, Math.min(srcH - clampedY, Math.floor(tileH)));

  if (clampedX === 0 && clampedY === 0 && w === srcW && h === srcH) {
    const res = jsQR(src, srcW, srcH, { inversionAttempts: 'attemptBoth' });
    return res?.data?.trim() || null;
  }

  const tile = new Uint8ClampedArray(w * h * 4);
  const rowBytes = w * 4;
  for (let row = 0; row < h; row++) {
    const srcOffset = ((clampedY + row) * srcW + clampedX) * 4;
    tile.set(src.subarray(srcOffset, srcOffset + rowBytes), row * rowBytes);
  }

  const res = jsQR(tile, w, h, { inversionAttempts: 'attemptBoth' });
  return res?.data?.trim() || null;
}

function decodeQrFromRawRgba(
  rgba: Uint8ClampedArray,
  width: number,
  height: number,
): string | null {
  if (width <= 0 || height <= 0) return null;

  // 1. Downscaled full-desktop pass for big QR codes (fast even on 4K displays).
  const maxDim = 1440;
  if (Math.max(width, height) > maxDim) {
    const scale = maxDim / Math.max(width, height);
    const dw = Math.max(1, Math.round(width * scale));
    const dh = Math.max(1, Math.round(height * scale));
    const down = new Uint8ClampedArray(dw * dh * 4);
    for (let y = 0; y < dh; y++) {
      const sy = Math.min(height - 1, Math.floor(y / scale));
      for (let x = 0; x < dw; x++) {
        const sx = Math.min(width - 1, Math.floor(x / scale));
        const si = (sy * width + sx) * 4;
        const di = (y * dw + x) * 4;
        down[di] = rgba[si];
        down[di + 1] = rgba[si + 1];
        down[di + 2] = rgba[si + 2];
        down[di + 3] = 255;
      }
    }
    const foundFull = scanRgbaSlice(down, dw, dh, 0, 0, dw, dh);
    if (foundFull) return foundFull;
  } else {
    const foundFull = scanRgbaSlice(rgba, width, height, 0, 0, width, height);
    if (foundFull) return foundFull;
  }

  // 2. Native-resolution 2x2 overlapping grid for medium QR codes.
  const tile2W = Math.round(width * 0.58);
  const tile2H = Math.round(height * 0.58);
  for (const gy of [0, height - tile2H]) {
    for (const gx of [0, width - tile2W]) {
      const found = scanRgbaSlice(rgba, width, height, gx, gy, tile2W, tile2H);
      if (found) return found;
    }
  }

  // 3. Native-resolution 3x3 overlapping grid for small QR codes in browser/messenger windows.
  const tile3W = Math.round(width * 0.42);
  const tile3H = Math.round(height * 0.42);
  const xs = [0, Math.round((width - tile3W) / 2), width - tile3W];
  const ys = [0, Math.round((height - tile3H) / 2), height - tile3H];
  for (const gy of ys) {
    for (const gx of xs) {
      const found = scanRgbaSlice(rgba, width, height, gx, gy, tile3W, tile3H);
      if (found) return found;
    }
  }

  return null;
}

/**
 * Captures the desktop via native Win32 GDI (temporarily hiding Aether so any
 * overlapping QR code is exposed) and decodes the QR code locally in-memory.
 */
export async function scanQrFromScreen(): Promise<string | null> {
  if (!isTauriEnv()) {
    throw new Error('screen_scan_desktop_only');
  }

  const raw = await invoke<ArrayBuffer>('capture_screen_rgba', {
    hideWindow: true,
  });
  const bytes = new Uint8Array(raw);
  if (bytes.byteLength < 8) {
    throw new Error('invalid_capture_buffer');
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const width = view.getUint32(0, true);
  const height = view.getUint32(4, true);
  const expectedBytes = 8 + width * height * 4;
  if (bytes.byteLength < expectedBytes) {
    throw new Error('truncated_capture_buffer');
  }

  const rgba = new Uint8ClampedArray(
    bytes.buffer,
    bytes.byteOffset + 8,
    width * height * 4,
  );
  return decodeQrFromRawRgba(rgba, width, height);
}
