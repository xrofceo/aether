import { useCallback, useEffect, useRef, useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { Link2, X } from 'lucide-react';
import { useAether } from '../state/AetherContext';
import { useI18n } from '../i18n';
import { AETHER_EASE_VELVET } from '../motion/presets';

export const CLIPBOARD_WATCHER_KEY = 'aether.clipboardWatcher.v1';
const CLIPBOARD_EVENT = 'aether:clipboard-watcher-changed';

const PROFILE_SCHEMES = [
  'vless://',
  'vmess://',
  'trojan://',
  'ss://',
  'hy2://',
  'hysteria2://',
  'tuic://',
  'wg://',
];

const SUB_KEYWORDS = ['sub', 'subscribe', 'clash', 'xray', 'sing', 'token'];
const SUB_EXTENSIONS = ['.yaml', '.yml', '.txt', '.json'];

export type ClipboardLinkKind = 'profile' | 'subscription' | 'bundle';

export interface DetectedClipboardLink {
  kind: ClipboardLinkKind;
  value: string;
  preview: string;
}

function readWatcherEnabled(): boolean {
  try {
    const saved = window.localStorage.getItem(CLIPBOARD_WATCHER_KEY);
    return saved === null ? true : saved === 'true';
  } catch {
    return true;
  }
}

export function useClipboardWatcherEnabled(): [boolean, (next: boolean) => void] {
  const [enabled, setEnabledState] = useState<boolean>(readWatcherEnabled);

  useEffect(() => {
    const handleSync = () => {
      setEnabledState(readWatcherEnabled());
    };
    window.addEventListener(CLIPBOARD_EVENT, handleSync);
    window.addEventListener('storage', handleSync);
    return () => {
      window.removeEventListener(CLIPBOARD_EVENT, handleSync);
      window.removeEventListener('storage', handleSync);
    };
  }, []);

  const setEnabled = useCallback((next: boolean) => {
    setEnabledState(next);
    try {
      window.localStorage.setItem(CLIPBOARD_WATCHER_KEY, String(next));
      window.dispatchEvent(new Event(CLIPBOARD_EVENT));
    } catch {
      // Ignore storage errors
    }
  }, []);

  return [enabled, setEnabled];
}

function shortenPreview(raw: string): string {
  if (raw.length <= 46) return raw;
  return `${raw.slice(0, 30)}…${raw.slice(-12)}`;
}

function deriveSubscriptionName(urlStr: string): string {
  try {
    const parsed = new URL(urlStr);
    const host = parsed.hostname.replace(/^www\./i, '');
    return host || 'Subscription';
  } catch {
    return 'Subscription';
  }
}

function detectClipboardLink(rawText: string): DetectedClipboardLink | null {
  const trimmed = rawText.trim();
  if (!trimmed || trimmed.length > 8192 || /\s/.test(trimmed)) return null;
  const lower = trimmed.toLowerCase();

  if (lower.startsWith('aether-share://')) {
    return {
      kind: 'bundle',
      value: trimmed,
      preview: shortenPreview(trimmed),
    };
  }

  if (PROFILE_SCHEMES.some((scheme) => lower.startsWith(scheme))) {
    return {
      kind: 'profile',
      value: trimmed,
      preview: shortenPreview(trimmed),
    };
  }

  if (lower.startsWith('sub://')) {
    return {
      kind: 'subscription',
      value: trimmed,
      preview: shortenPreview(trimmed),
    };
  }

  if (lower.startsWith('https://')) {
    try {
      const parsed = new URL(trimmed);
      const pathLower = parsed.pathname.toLowerCase();
      const fullLower = `${parsed.hostname}${parsed.pathname}${parsed.search}`.toLowerCase();
      const hasKeyword = SUB_KEYWORDS.some((kw) => fullLower.includes(kw));
      const hasExt = SUB_EXTENSIONS.some((ext) => pathLower.endsWith(ext));
      const hasTokenParam =
        parsed.searchParams.has('token') || parsed.searchParams.has('key');

      if (hasKeyword || hasExt || hasTokenParam) {
        return {
          kind: 'subscription',
          value: trimmed,
          preview: shortenPreview(`${parsed.hostname}${parsed.pathname}`),
        };
      }
    } catch {
      return null;
    }
  }

  return null;
}

export interface ClipboardToastProps {
  onImportRaw?: (raw: string) => Promise<void>;
}

export function ClipboardToast({ onImportRaw }: ClipboardToastProps) {
  const { importProfile, addGroup, profiles, groups, notify } = useAether();
  const { locale } = useI18n();
  const isRu = locale === 'ru';
  const prefersReducedMotion = Boolean(useReducedMotion());
  const [watcherEnabled] = useClipboardWatcherEnabled();

  const [detected, setDetected] = useState<DetectedClipboardLink | null>(null);
  const [importing, setImporting] = useState(false);

  const seenRef = useRef<Set<string>>(new Set());
  const existingLinksRef = useRef<Set<string>>(new Set());

  useEffect(() => {
    const next = new Set<string>();
    for (const p of profiles) {
      if (p.shareLink) next.add(p.shareLink.trim());
    }
    for (const g of groups) {
      if (g.url) next.add(g.url.trim());
    }
    existingLinksRef.current = next;
  }, [groups, profiles]);

  const checkClipboard = useCallback(async () => {
    if (!watcherEnabled) return;
    if (document.visibilityState !== 'visible') return;
    if (typeof navigator === 'undefined' || !navigator.clipboard?.readText) return;

    try {
      const text = await navigator.clipboard.readText();
      const candidate = detectClipboardLink(text);
      if (!candidate) return;
      if (seenRef.current.has(candidate.value)) return;
      if (existingLinksRef.current.has(candidate.value)) {
        seenRef.current.add(candidate.value);
        return;
      }
      setDetected(candidate);
    } catch {
      // Silently ignore clipboard permission errors
    }
  }, [watcherEnabled]);

  useEffect(() => {
    if (!watcherEnabled) {
      setDetected(null);
      return;
    }

    const handleFocus = () => {
      void checkClipboard();
    };
    const handleVisibility = () => {
      if (document.visibilityState === 'visible') {
        void checkClipboard();
      }
    };

    window.addEventListener('focus', handleFocus);
    document.addEventListener('visibilitychange', handleVisibility);
    return () => {
      window.removeEventListener('focus', handleFocus);
      document.removeEventListener('visibilitychange', handleVisibility);
    };
  }, [checkClipboard, watcherEnabled]);

  const handleDismiss = useCallback(() => {
    if (detected) {
      seenRef.current.add(detected.value);
    }
    setDetected(null);
  }, [detected]);

  const handleImport = useCallback(async () => {
    if (!detected || importing) return;
    setImporting(true);
    try {
      if (onImportRaw) {
        await onImportRaw(detected.value);
      } else if (detected.kind === 'subscription') {
        await addGroup(deriveSubscriptionName(detected.value), detected.value);
      } else {
        await importProfile(detected.value);
      }
      seenRef.current.add(detected.value);
      setDetected(null);
    } catch (err) {
      notify(
        err instanceof Error
          ? err.message
          : isRu
            ? 'Не удалось импортировать'
            : 'Import failed',
      );
    } finally {
      setImporting(false);
    }
  }, [addGroup, detected, importProfile, importing, isRu, notify, onImportRaw]);

  const kindLabel =
    detected?.kind === 'subscription'
      ? isRu
        ? 'Найдена подписка'
        : 'Subscription detected'
      : detected?.kind === 'bundle'
        ? isRu
          ? 'Найден конфиг Aether'
          : 'Share bundle detected'
        : isRu
          ? 'Найдена ссылка узла'
          : 'Server link detected';

  return (
    <AnimatePresence>
      {detected && (
        <motion.div
          role="status"
          aria-live="polite"
          initial={
            prefersReducedMotion
              ? { opacity: 0 }
              : { opacity: 0, y: 14, filter: 'blur(6px)' }
          }
          animate={{ opacity: 1, y: 0, filter: 'blur(0px)' }}
          exit={
            prefersReducedMotion
              ? { opacity: 0 }
              : { opacity: 0, y: 10, filter: 'blur(4px)' }
          }
          transition={{ duration: 0.24, ease: AETHER_EASE_VELVET }}
          className="fixed bottom-4 left-1/2 -translate-x-1/2 z-[120] w-[min(360px,calc(100%-24px))] rounded-[12px] border border-[var(--border-rim)] bg-[var(--bg-elevated)]/92 backdrop-blur-xl px-3.5 py-2.5 shadow-[0_14px_38px_rgba(0,0,0,0.45)] flex items-center gap-3"
        >
          <div className="shrink-0 w-7 h-7 rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] flex items-center justify-center text-[var(--text-secondary)]">
            <Link2 className="w-3.5 h-3.5" strokeWidth={1.6} />
          </div>

          <div className="min-w-0 flex-1">
            <div className="text-[11.5px] font-medium text-[var(--text-primary)] leading-[1.2]">
              {kindLabel}
            </div>
            <div className="text-[10.5px] font-mono text-[var(--text-muted)] truncate mt-0.5 leading-[1.25]">
              {detected.preview}
            </div>
          </div>

          <button
            type="button"
            disabled={importing}
            onClick={() => void handleImport()}
            className="shrink-0 h-[26px] px-2.5 rounded-[7px] border border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)] hover:bg-[var(--surface-glass-hover)] text-[11px] font-medium text-[var(--text-primary)] disabled:opacity-50 transition-colors"
          >
            {importing
              ? '...'
              : isRu
                ? 'Импортировать'
                : 'Import'}
          </button>

          <button
            type="button"
            aria-label={isRu ? 'Закрыть' : 'Dismiss'}
            onClick={handleDismiss}
            className="shrink-0 text-[var(--text-muted)] hover:text-[var(--text-primary)] transition-colors p-0.5"
          >
            <X className="w-3.5 h-3.5" strokeWidth={1.6} />
          </button>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
