import type { ReactNode } from 'react';
import { motion } from 'framer-motion';
import { isAndroidEnv, isTauriEnv } from '../lib/windowBridge';
import { AETHER_EASE_VELVET } from '../motion/presets';
import { useAether } from '../state/AetherContext';

export interface BrowserPreviewFrameProps {
  children: ReactNode;
}

export function BrowserPreviewFrame({ children }: BrowserPreviewFrameProps) {
  const { windowMode } = useAether();

  if (isAndroidEnv()) {
    return (
      <div className="relative flex h-dvh w-full flex-col overflow-hidden bg-[var(--bg-canvas)]">
        {children}
      </div>
    );
  }

  if (isTauriEnv()) {
    return (
      <div className="relative flex h-full w-full flex-col overflow-hidden bg-[var(--bg-canvas)]">
        {children}
      </div>
    );
  }

  const frameWidth = windowMode === 'pro' ? 980 : windowMode === 'mini' ? 280 : 380;
  const frameHeight = windowMode === 'mini' ? 44 : 580;

  return (
    <div
      className="relative flex min-h-full w-full flex-col items-center justify-center overflow-hidden bg-[var(--bg-studio)] p-3"
    >
      <motion.div
        initial={false}
        animate={{ width: frameWidth, height: frameHeight }}
        transition={{ duration: 0.36, ease: AETHER_EASE_VELVET }}
        className={`relative flex max-w-[calc(100vw-24px)] flex-col overflow-hidden ${
          windowMode === 'mini' ? 'rounded-[12px]' : 'rounded-[14px]'
        } border border-[var(--border-rim)] bg-[var(--bg-canvas)]`}
        style={{
          boxShadow:
            '0 30px 90px rgba(0, 0, 0, 0.35), 0 0 0 1px var(--border-hairline)',
        }}
      >
        {children}
      </motion.div>

      <div className="mt-4 select-none text-[10px] tracking-[0.04em] text-[var(--text-muted)] opacity-60">
        Ctrl+K palette · Ctrl+\ Pro
      </div>
    </div>
  );
}
