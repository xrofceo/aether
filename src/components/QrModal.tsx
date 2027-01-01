import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ChangeEvent,
  type DragEvent,
} from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Check, Copy, QrCode, ScanLine, Upload, X } from 'lucide-react';
import QRCode from 'qrcode';
import jsQR from 'jsqr';
import { useI18n } from '../i18n';
import { scanQrFromScreen } from '../lib/qrScreenScan';
import { isAndroidEnv, isTauriEnv } from '../lib/windowBridge';
import { MODAL_BACKDROP_VARIANTS, MODAL_PANEL_VARIANTS } from '../motion/presets';

export type QrModalMode = 'show' | 'scan';

export interface QrModalProps {
  open: boolean;
  initialMode?: QrModalMode;
  title?: string;
  shareLink?: string | null;
  onClose: () => void;
  onImportUri: (uri: string) => void | Promise<void>;
}

const MAX_SCAN_DIMENSION = 1600;

async function decodeQrFromBlob(blob: Blob): Promise<string | null> {
  const objectUrl = URL.createObjectURL(blob);
  try {
    const img = await new Promise<HTMLImageElement>((resolve, reject) => {
      const element = new Image();
      element.onload = () => resolve(element);
      element.onerror = () => reject(new Error('image_load_failed'));
      element.src = objectUrl;
    });

    const natW = img.naturalWidth || img.width;
    const natH = img.naturalHeight || img.height;
    if (natW <= 0 || natH <= 0) return null;

    const scale = Math.min(1, MAX_SCAN_DIMENSION / Math.max(natW, natH));
    const width = Math.max(1, Math.round(natW * scale));
    const height = Math.max(1, Math.round(natH * scale));

    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return null;

    ctx.drawImage(img, 0, 0, width, height);
    const imageData = ctx.getImageData(0, 0, width, height);
    const decoded = jsQR(imageData.data, imageData.width, imageData.height, {
      inversionAttempts: 'attemptBoth',
    });

    return decoded?.data?.trim() || null;
  } finally {
    URL.revokeObjectURL(objectUrl);
  }
}

export function QrModal({
  open,
  initialMode = 'show',
  title,
  shareLink,
  onClose,
  onImportUri,
}: QrModalProps) {
  const { t } = useI18n();
  const [mode, setMode] = useState<QrModalMode>(initialMode);
  const [qrDataUrl, setQrDataUrl] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const [dragOver, setDragOver] = useState(false);
  const [decoding, setDecoding] = useState(false);
  const [scanningScreen, setScanningScreen] = useState(false);
  const [decodedUri, setDecodedUri] = useState<string | null>(null);
  const [scanError, setScanError] = useState<string | null>(null);

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const copyTimerRef = useRef<number | null>(null);

  useEffect(() => {
    if (!open) return;
    setMode(initialMode);
    setCopied(false);
    setDecodedUri(null);
    setScanError(null);
    setDecoding(false);
    setScanningScreen(false);
    setDragOver(false);
  }, [open, initialMode, shareLink]);

  useEffect(() => {
    return () => {
      if (copyTimerRef.current !== null) {
        window.clearTimeout(copyTimerRef.current);
      }
    };
  }, []);

  useEffect(() => {
    if (!open || mode !== 'show' || !shareLink?.trim()) {
      setQrDataUrl(null);
      return;
    }

    let cancelled = false;
    QRCode.toDataURL(shareLink.trim(), {
      width: 224,
      margin: 2,
      errorCorrectionLevel: 'M',
      color: {
        dark: '#09090d',
        light: '#ffffff',
      },
    })
      .then((url) => {
        if (!cancelled) setQrDataUrl(url);
      })
      .catch(() => {
        if (!cancelled) setQrDataUrl(null);
      });

    return () => {
      cancelled = true;
    };
  }, [open, mode, shareLink]);

  const handleImageBlob = useCallback(
    async (blob: Blob) => {
      setDecoding(true);
      setScanError(null);
      setDecodedUri(null);
      try {
        const result = await decodeQrFromBlob(blob);
        if (!result) {
          setScanError(t.qrModal.errorNoQr);
          return;
        }
        setDecodedUri(result);
        try {
          await onImportUri(result);
        } catch {
          setScanError(t.qrModal.errorImport);
        }
      } catch {
        setScanError(t.qrModal.errorLoad);
      } finally {
        setDecoding(false);
      }
    },
    [onImportUri, t.qrModal.errorImport, t.qrModal.errorLoad, t.qrModal.errorNoQr],
  );

  const handleScanScreen = useCallback(async () => {
    if (!isTauriEnv()) {
      setScanError(t.qrModal.errorScreenUnsupported);
      return;
    }
    setScanningScreen(true);
    setScanError(null);
    setDecodedUri(null);
    try {
      const result = await scanQrFromScreen();
      if (!result) {
        setScanError(t.qrModal.errorNoQrScreen);
        return;
      }
      setDecodedUri(result);
      try {
        await onImportUri(result);
      } catch {
        setScanError(t.qrModal.errorImport);
      }
    } catch {
      setScanError(t.qrModal.errorNoQrScreen);
    } finally {
      setScanningScreen(false);
    }
  }, [
    onImportUri,
    t.qrModal.errorImport,
    t.qrModal.errorNoQrScreen,
    t.qrModal.errorScreenUnsupported,
  ]);

  useEffect(() => {
    if (!open) return;

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onClose();
      }
    };

    const handlePaste = (e: ClipboardEvent) => {
      const items = e.clipboardData?.items;
      if (!items) return;
      for (const item of Array.from(items)) {
        if (item.type.startsWith('image/')) {
          const file = item.getAsFile();
          if (file) {
            e.preventDefault();
            setMode('scan');
            void handleImageBlob(file);
            return;
          }
        }
      }
    };

    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('paste', handlePaste);
    return () => {
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('paste', handlePaste);
    };
  }, [open, onClose, handleImageBlob]);

  const handleCopy = useCallback(async () => {
    const trimmed = shareLink?.trim();
    if (!trimmed) return;
    try {
      await navigator.clipboard.writeText(trimmed);
      setCopied(true);
      if (copyTimerRef.current !== null) window.clearTimeout(copyTimerRef.current);
      copyTimerRef.current = window.setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard API may be blocked in restricted contexts
    }
  }, [shareLink]);

  const handleFileChange = (e: ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (file) {
      void handleImageBlob(file);
    }
  };

  const handleDrop = (e: DragEvent<HTMLDivElement>) => {
    e.preventDefault();
    setDragOver(false);
    const file = Array.from(e.dataTransfer.files).find((f) => f.type.startsWith('image/'));
    if (file) {
      void handleImageBlob(file);
    } else if (e.dataTransfer.files.length > 0) {
      setScanError(t.qrModal.errorLoad);
    }
  };

  const hasShareLink = Boolean(shareLink?.trim());

  return (
    <AnimatePresence>
      {open ? (
        <motion.div
          role="dialog"
          aria-modal="true"
          aria-label={title ?? t.qrModal.title}
          variants={MODAL_BACKDROP_VARIANTS}
          initial="hidden"
          animate="visible"
          exit="exit"
          onClick={onClose}
          className="fixed inset-0 z-50 flex items-center justify-center bg-[rgba(6,6,8,0.72)] p-4 backdrop-blur-[10px]"
        >
          <motion.div
            variants={MODAL_PANEL_VARIANTS}
            initial="hidden"
            animate="visible"
            exit="exit"
            onClick={(e) => e.stopPropagation()}
            className="flex w-[368px] max-w-full flex-col overflow-hidden rounded-[12px] border border-[var(--border-rim)] bg-[var(--bg-elevated)]/95 shadow-[0_24px_80px_rgba(0,0,0,0.48)]"
          >
            {/* Header */}
            <div className="flex items-center justify-between border-b border-[var(--border-hairline)] px-4 py-3">
              <div className="min-w-0">
                <h2 className="truncate text-[13.5px] font-medium tracking-[-0.01em] text-[var(--text-primary)]">
                  {title ?? t.qrModal.title}
                </h2>
              </div>
              <button
                type="button"
                onClick={onClose}
                aria-label={t.qrModal.close}
                className="flex h-[26px] w-[26px] shrink-0 items-center justify-center rounded-[7px] text-[var(--text-muted)] transition-colors hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)] focus-visible:outline-none"
              >
                <X aria-hidden="true" strokeWidth={1.6} className="h-3.5 w-3.5" />
              </button>
            </div>

            {/* Mode tabs */}
            <div
              role="tablist"
              aria-label={t.qrModal.title}
              className="mx-4 mt-3.5 grid grid-cols-2 gap-1 rounded-[8px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5"
            >
              <button
                type="button"
                role="tab"
                aria-selected={mode === 'show'}
                onClick={() => setMode('show')}
                className={`flex h-[28px] items-center justify-center gap-1.5 rounded-[6px] text-[12px] transition-colors focus-visible:outline-none ${
                  mode === 'show'
                    ? 'bg-[var(--surface-glass-active)] font-medium text-[var(--text-primary)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'
                }`}
              >
                <QrCode aria-hidden="true" strokeWidth={1.6} className="h-3.5 w-3.5" />
                <span>{t.qrModal.tabShow}</span>
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={mode === 'scan'}
                onClick={() => setMode('scan')}
                className={`flex h-[28px] items-center justify-center gap-1.5 rounded-[6px] text-[12px] transition-colors focus-visible:outline-none ${
                  mode === 'scan'
                    ? 'bg-[var(--surface-glass-active)] font-medium text-[var(--text-primary)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'
                }`}
              >
                <ScanLine aria-hidden="true" strokeWidth={1.6} className="h-3.5 w-3.5" />
                <span>{t.qrModal.tabScan}</span>
              </button>
            </div>

            {/* Body */}
            <div className="px-4 py-4">
              {mode === 'show' ? (
                <div className="flex flex-col items-center">
                  <p className="mb-3.5 text-center text-[11.5px] leading-relaxed text-[var(--text-secondary)]">
                    {t.qrModal.subtitleShow}
                  </p>

                  {hasShareLink && qrDataUrl ? (
                    <div className="rounded-[12px] border border-[var(--border-rim)] bg-white p-2.5 shadow-sm">
                      <img
                        src={qrDataUrl}
                        alt={t.qrModal.previewAlt}
                        className="block h-[208px] w-[208px] rounded-[4px]"
                      />
                    </div>
                  ) : (
                    <div className="flex h-[228px] w-[228px] items-center justify-center rounded-[12px] border border-dashed border-[var(--border-rim)] bg-[var(--surface-glass)] px-6 text-center text-[12px] text-[var(--text-muted)]">
                      {t.qrModal.noLink}
                    </div>
                  )}

                  {hasShareLink ? (
                    <div className="selectable mt-3 w-full truncate rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] px-2.5 py-1.5 font-mono text-[10.5px] text-[var(--text-muted)]">
                      {shareLink}
                    </div>
                  ) : null}

                  <div className="mt-4 flex w-full items-center gap-2">
                    <button
                      type="button"
                      disabled={!hasShareLink}
                      onClick={() => void handleCopy()}
                      className="flex h-[34px] flex-1 items-center justify-center gap-1.5 rounded-[8px] border border-[var(--border-rim)] bg-[var(--surface-glass-active)] text-[12px] font-medium text-[var(--text-primary)] transition-colors hover:border-[var(--border-rim-bright)] hover:bg-[var(--surface-glass-hover)] focus-visible:outline-none disabled:opacity-40"
                    >
                      {copied ? (
                        <Check aria-hidden="true" strokeWidth={1.8} className="h-3.5 w-3.5 text-[var(--status-low)]" />
                      ) : (
                        <Copy aria-hidden="true" strokeWidth={1.6} className="h-3.5 w-3.5" />
                      )}
                      <span>{copied ? t.qrModal.copied : t.qrModal.copyLink}</span>
                    </button>
                    <button
                      type="button"
                      onClick={onClose}
                      className="flex h-[34px] items-center justify-center rounded-[8px] border border-[var(--border-hairline)] bg-transparent px-4 text-[12px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)] focus-visible:outline-none"
                    >
                      {t.qrModal.close}
                    </button>
                  </div>
                </div>
              ) : (
                <div className="flex flex-col items-center">
                  <p className="mb-3.5 text-center text-[11.5px] leading-relaxed text-[var(--text-secondary)]">
                    {t.qrModal.subtitleScan}
                  </p>

                  {!isAndroidEnv() && (
                  <button
                    type="button"
                    disabled={scanningScreen || decoding}
                    onClick={() => void handleScanScreen()}
                    className="mb-3 flex h-[36px] w-full items-center justify-center gap-2 rounded-[8px] border border-[var(--border-rim)] bg-[var(--surface-glass-active)] text-[12px] font-medium text-[var(--text-primary)] transition-colors hover:border-[var(--border-rim-bright)] hover:bg-[var(--surface-glass-hover)] focus-visible:outline-none disabled:opacity-50"
                  >
                    <ScanLine
                      aria-hidden="true"
                      strokeWidth={1.6}
                      className={`h-3.5 w-3.5 ${scanningScreen ? 'animate-pulse' : ''}`}
                    />
                    <span>
                      {scanningScreen ? t.qrModal.scanningScreen : t.qrModal.scanScreenButton}
                    </span>
                  </button>
                  )}

                  <div
                    onDragOver={(e) => {
                      e.preventDefault();
                      setDragOver(true);
                    }}
                    onDragLeave={() => setDragOver(false)}
                    onDrop={handleDrop}
                    className={`flex h-[188px] w-full flex-col items-center justify-center gap-2.5 rounded-[12px] border border-dashed px-5 text-center transition-colors ${
                      dragOver
                        ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)]'
                        : 'border-[var(--border-rim)] bg-[var(--surface-glass)]'
                    }`}
                  >
                    <Upload
                      aria-hidden="true"
                      strokeWidth={1.5}
                      className={`h-5 w-5 text-[var(--text-muted)] ${decoding ? 'animate-pulse' : ''}`}
                    />
                    <span className="text-[12px] text-[var(--text-secondary)]">
                      {decoding ? t.qrModal.decoding : t.qrModal.dropHint}
                    </span>
                    <button
                      type="button"
                      disabled={decoding}
                      onClick={() => fileInputRef.current?.click()}
                      className="mt-0.5 flex h-[30px] items-center justify-center rounded-[7px] border border-[var(--border-rim)] bg-[var(--surface-glass-active)] px-3.5 text-[11.5px] font-medium text-[var(--text-primary)] transition-colors hover:border-[var(--border-rim-bright)] hover:bg-[var(--surface-glass-hover)] focus-visible:outline-none disabled:opacity-50"
                    >
                      {t.qrModal.uploadButton}
                    </button>
                    <span className="text-[10.5px] text-[var(--text-dim)]">
                      {t.qrModal.pasteHint}
                    </span>
                    <input
                      ref={fileInputRef}
                      type="file"
                      accept="image/*"
                      capture={isAndroidEnv() ? 'environment' : undefined}
                      onChange={handleFileChange}
                      className="sr-only"
                      tabIndex={-1}
                    />
                  </div>

                  {scanError ? (
                    <div
                      role="alert"
                      className="mt-3 w-full rounded-[8px] border border-[var(--status-high)]/30 bg-[var(--status-high)]/10 px-3 py-2 text-[11.5px] text-[var(--status-high)]"
                    >
                      {scanError}
                    </div>
                  ) : null}

                  {decodedUri && !scanError ? (
                    <div
                      role="status"
                      className="mt-3 w-full rounded-[8px] border border-[var(--status-low)]/30 bg-[var(--status-low)]/10 px-3 py-2"
                    >
                      <div className="mb-1 flex items-center gap-1.5 text-[11px] font-medium text-[var(--status-low)]">
                        <Check aria-hidden="true" strokeWidth={1.8} className="h-3 w-3" />
                        <span>{t.qrModal.decoded}</span>
                      </div>
                      <div className="selectable truncate font-mono text-[10.5px] text-[var(--text-secondary)]">
                        {decodedUri}
                      </div>
                    </div>
                  ) : null}

                  <div className="mt-4 flex w-full justify-end">
                    <button
                      type="button"
                      onClick={onClose}
                      className="flex h-[34px] items-center justify-center rounded-[8px] border border-[var(--border-hairline)] bg-transparent px-4 text-[12px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)] focus-visible:outline-none"
                    >
                      {t.qrModal.close}
                    </button>
                  </div>
                </div>
              )}
            </div>
          </motion.div>
        </motion.div>
      ) : null}
    </AnimatePresence>
  );
}
