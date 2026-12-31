import type { ReactNode } from 'react';
import { motion } from 'framer-motion';
import { isTauriEnv } from '../lib/windowBridge';
import { AETHER_EASE_VELVET } from '../motion/presets';
import { useAether } from '../state/AetherContext';

export interface BrowserPreviewFrameProps {
  children: ReactNode;
}

export function BrowserPreviewFrame({ children }: BrowserPreviewFrameProps) {
  const { windowMode } = useAether();

  if (isTauriEnv()) {
    return (
      <div className="relative flex h-full w-full flex-col overflow-hidden bg-[var(--bg-canvas)]">
        {children}
      </div>
    );
  }

  return (
    <div
      className="relative flex min-h-full w-full flex-col items-center justify-center overflow-hidden bg-[var(--bg-studio)] p-3"
    >
      <motion.div
        initial={false}
        animate={{ width: windowMode === 'pro' ? 980 : 380 }}
        transition={{ duration: 0.42, ease: AETHER_EASE_VELVET }}
        className="relative flex h-[580px] max-w-[calc(100vw-24px)] flex-col overflow-hidden rounded-[14px] border border-[var(--border-rim)] bg-[var(--bg-canvas)]"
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
