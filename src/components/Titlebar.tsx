import { useCallback, useEffect, useState, type MouseEvent } from 'react';
import { AnimatePresence, motion } from 'framer-motion';
import { Maximize2, Minimize2 } from 'lucide-react';
import {
  closeNativeWindow,
  isAndroidEnv,
  isWindowMaximized,
  minimizeNativeWindow,
  toggleWindowMaximize,
} from '../lib/windowBridge';
import { AETHER_EASE_VELVET } from '../motion/presets';
import { useAether } from '../state/AetherContext';

export interface TitlebarProps {
  className?: string;
}

export function Titlebar({ className = 'relative' }: TitlebarProps) {
  const { windowMode, setWindowMode, toggleWindowMode, actionNotice } = useAether();
  const isPro = windowMode === 'pro';
  const android = isAndroidEnv();
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    if (android) return;
    let active = true;
    const syncMaxState = () => {
      void isWindowMaximized().then((max) => {
        if (active) setIsMaximized(max);
      });
    };
    syncMaxState();
    window.addEventListener('resize', syncMaxState);
    return () => {
      active = false;
      window.removeEventListener('resize', syncMaxState);
    };
  }, [android]);

  const handleToggleMaximize = useCallback(async () => {
    if (android) return;
    const next = await toggleWindowMaximize();
    setIsMaximized(next);
  }, [android]);

  const handleHeaderDoubleClick = useCallback(
    (e: MouseEvent<HTMLElement>) => {
      if (android) return;
      if ((e.target as HTMLElement).closest('button, .no-drag')) return;
      void handleToggleMaximize();
    },
    [android, handleToggleMaximize],
  );

  return (
    <header
      data-tauri-drag-region={!android ? true : undefined}
      onDoubleClick={handleHeaderDoubleClick}
      style={android ? { paddingTop: 'env(safe-area-inset-top)' } : undefined}
      className={`${android ? '' : 'drag-region'} flex min-h-[38px] w-full shrink-0 items-center justify-between border-b transition-colors duration-300 ${
        isPro && !android ? 'border-[var(--border-hairline)]' : 'border-transparent'
      } ${className}`}
    >
      <div
        data-tauri-drag-region={!android ? true : undefined}
        className="pointer-events-none select-none py-2.5 pl-5 text-[14px] font-medium leading-none tracking-[-0.02em] text-[var(--text-primary)]"
      >
        aether
      </div>

      <div
        aria-live="polite"
        className="pointer-events-none absolute inset-x-0 flex items-center justify-center"
        style={android ? { paddingTop: 'env(safe-area-inset-top)' } : undefined}
      >
        <AnimatePresence mode="wait">
          {(!isPro || android) && actionNotice ? (
            <motion.span
              key={actionNotice}
              initial={{ opacity: 0, y: 2, filter: 'blur(2px)' }}
              animate={{ opacity: 1, y: 0, filter: 'blur(0px)' }}
              exit={{ opacity: 0, y: -2, filter: 'blur(2px)' }}
              transition={{ duration: 0.2, ease: AETHER_EASE_VELVET }}
              className="text-[11px] leading-none tracking-[-0.005em] text-[var(--text-secondary)]"
            >
              {actionNotice}
            </motion.span>
          ) : null}
        </AnimatePresence>
      </div>

      {!android ? (
      <div className="no-drag relative z-10 flex items-center gap-0.5 pr-3">
        <button
          type="button"
          onClick={() => setWindowMode('mini')}
          aria-label="Mini Pill mode"
          title="Mini Pill"
          className="no-drag group flex h-[28px] w-[28px] items-center justify-center rounded-[6px] text-[var(--text-muted)] transition-colors hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-rim-bright)]"
        >
          <span className="h-[6px] w-[12px] rounded-full border border-current opacity-80 transition-opacity group-hover:opacity-100" />
        </button>

        <button
          type="button"
          onClick={toggleWindowMode}
          aria-label="Toggle Pro Mode"
          aria-pressed={isPro}
          title="Toggle Pro Mode (Ctrl+\)"
          className="no-drag group flex h-[28px] w-[28px] items-center justify-center rounded-[6px] transition-colors hover:bg-[var(--surface-glass-hover)] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-rim-bright)]"
        >
          <span
            className={`flex h-[12px] w-[12px] items-center justify-center rounded-full border transition-colors duration-200 ${
              isPro ? 'border-[var(--border-rim-bright)]' : 'border-transparent'
            }`}
          >
            <span
              className={`h-[4.5px] w-[4.5px] rounded-full transition-colors duration-200 ${
                isPro
                  ? 'bg-[var(--accent-color)]'
                  : 'bg-[var(--text-muted)] group-hover:bg-[var(--text-primary)]'
              }`}
            />
          </span>
        </button>

        <button
          type="button"
          onClick={() => void minimizeNativeWindow()}
          aria-label="Minimize window"
          title="Minimize"
          className="no-drag group flex h-[28px] w-[28px] items-center justify-center rounded-[6px] transition-colors hover:bg-[var(--surface-glass-hover)] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-rim-bright)]"
        >
          <span className="h-[1px] w-[10px] bg-[var(--text-secondary)] transition-colors duration-200 group-hover:bg-[var(--text-primary)]" />
        </button>

        <button
          type="button"
          onClick={() => void handleToggleMaximize()}
          aria-label={isMaximized ? 'Restore window' : 'Maximize window'}
          title={isMaximized ? 'Restore' : 'Maximize'}
          className="no-drag group flex h-[28px] w-[28px] items-center justify-center rounded-[6px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-rim-bright)]"
        >
          {isMaximized ? (
            <Minimize2 className="h-[11px] w-[11px]" strokeWidth={1.6} aria-hidden="true" />
          ) : (
            <Maximize2 className="h-[11px] w-[11px]" strokeWidth={1.6} aria-hidden="true" />
          )}
        </button>

        <button
          type="button"
          onClick={() => void closeNativeWindow()}
          aria-label="Close window"
          title="Close"
          className="no-drag group flex h-[28px] w-[28px] items-center justify-center rounded-[6px] text-[var(--text-secondary)] transition-colors hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)] focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-rim-bright)]"
        >
          <svg
            width="10"
            height="10"
            viewBox="0 0 10 10"
            fill="none"
            aria-hidden="true"
            className="transition-colors duration-200"
          >
            <path
              d="M1.25 1.25L8.75 8.75M8.75 1.25L1.25 8.75"
              stroke="currentColor"
              strokeWidth="1.15"
              strokeLinecap="round"
            />
          </svg>
        </button>
      </div>
      ) : null}
    </header>
  );
}
