export const SHARE_BUNDLE_PREFIX = 'aether-share://v1.';

export interface AetherShareBundleSimple {
  proxy: string;
  direct: string;
  block: string;
  warpBypass: string;
}

export interface AetherShareBundle {
  v: 1;
  name: string;
  nodeUri?: string;
  subUrl?: string;
  routeName?: string;
  defaultOutbound?: number;
  simple?: AetherShareBundleSimple;
}

const BASE64URL_RE = /^[A-Za-z0-9\-_]+$/;

function bytesToBase64Url(bytes: Uint8Array): string {
  let binary = '';
  const chunkSize = 0x8000;
  for (let i = 0; i < bytes.length; i += chunkSize) {
    const chunk = bytes.subarray(i, i + chunkSize);
    binary += String.fromCharCode(...chunk);
  }
  return btoa(binary)
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');
}

function base64UrlToBytes(input: string): Uint8Array | null {
  if (!input || !BASE64URL_RE.test(input)) return null;
  const remainder = input.length % 4;
  if (remainder === 1) return null;

  const base64 = input
    .replace(/-/g, '+')
    .replace(/_/g, '/')
    .padEnd(input.length + ((4 - remainder) % 4), '=');

  try {
    const binary = atob(base64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) {
      bytes[i] = binary.charCodeAt(i);
    }
    return bytes;
  } catch {
    return null;
  }
}

export function isShareBundleUri(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed.toLowerCase().startsWith(SHARE_BUNDLE_PREFIX)) return false;
  return trimmed.length > SHARE_BUNDLE_PREFIX.length;
}

export function encodeShareBundle(bundle: AetherShareBundle): string {
  const payload: AetherShareBundle = {
    v: 1,
    name: bundle.name,
  };

  if (bundle.nodeUri !== undefined) payload.nodeUri = bundle.nodeUri;
  if (bundle.subUrl !== undefined) payload.subUrl = bundle.subUrl;
  if (bundle.routeName !== undefined) payload.routeName = bundle.routeName;
  if (bundle.defaultOutbound !== undefined && Number.isFinite(bundle.defaultOutbound)) {
    payload.defaultOutbound = bundle.defaultOutbound;
  }
  if (bundle.simple !== undefined) {
    payload.simple = {
      proxy: bundle.simple.proxy,
      direct: bundle.simple.direct,
      block: bundle.simple.block,
      warpBypass: bundle.simple.warpBypass,
    };
  }

  const utf8 = new TextEncoder().encode(JSON.stringify(payload));
  return `${SHARE_BUNDLE_PREFIX}${bytesToBase64Url(utf8)}`;
}

function parseSimple(raw: unknown): AetherShareBundleSimple | undefined {
  if (!raw || typeof raw !== 'object' || Array.isArray(raw)) return undefined;
  const rec = raw as Record<string, unknown>;
  if (
    typeof rec.proxy !== 'string' ||
    typeof rec.direct !== 'string' ||
    typeof rec.block !== 'string' ||
    typeof rec.warpBypass !== 'string'
  ) {
    return undefined;
  }
  return {
    proxy: rec.proxy,
    direct: rec.direct,
    block: rec.block,
    warpBypass: rec.warpBypass,
  };
}

export function decodeShareBundle(raw: string): AetherShareBundle | null {
  if (!isShareBundleUri(raw)) return null;

  const trimmed = raw.trim();
  const encoded = trimmed.slice(SHARE_BUNDLE_PREFIX.length);
  const bytes = base64UrlToBytes(encoded);
  if (!bytes) return null;

  let parsed: unknown;
  try {
    const json = new TextDecoder('utf-8', { fatal: false }).decode(bytes);
    parsed = JSON.parse(json);
  } catch {
    return null;
  }

  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
    return null;
  }

  const rec = parsed as Record<string, unknown>;
  if (rec.v !== 1) return null;
  if (typeof rec.name !== 'string' || !rec.name.trim()) return null;

  const result: AetherShareBundle = {
    v: 1,
    name: rec.name,
  };

  if (typeof rec.nodeUri === 'string') result.nodeUri = rec.nodeUri;
  if (typeof rec.subUrl === 'string') result.subUrl = rec.subUrl;
  if (typeof rec.routeName === 'string') result.routeName = rec.routeName;
  if (typeof rec.defaultOutbound === 'number' && Number.isFinite(rec.defaultOutbound)) {
    result.defaultOutbound = rec.defaultOutbound;
  }

  const simple = parseSimple(rec.simple);
  if (simple) result.simple = simple;

  return result;
}
