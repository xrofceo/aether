import { useEffect } from 'react';
import { AnimatePresence, MotionConfig } from 'framer-motion';
import {
  BrowserPreviewFrame,
  CommandPalette,
  CompactPane,
  Titlebar,
} from './components';
import { ProWorkspace } from './components/pro';
import { AetherProvider, useAether } from './state/AetherContext';
import { ThemeProvider } from './state/ThemeContext';

function AetherShell() {
  const { windowMode, toggleWindowMode, commandPaletteOpen, setCommandPaletteOpen } = useAether();

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCommandPaletteOpen(!commandPaletteOpen);
        return;
      }
      if (mod && e.key === '\\') {
        e.preventDefault();
        toggleWindowMode();
        return;
      }
      if (e.key === 'Escape' && commandPaletteOpen) {
        e.preventDefault();
        setCommandPaletteOpen(false);
      }
    };

    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [commandPaletteOpen, setCommandPaletteOpen, toggleWindowMode]);

  return (
    <BrowserPreviewFrame>
      <div className="relative flex h-full w-full overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
        <Titlebar className="absolute top-0 inset-x-0 z-30" />

        <div className="flex h-full w-full flex-row overflow-hidden">
          <CompactPane />
          <AnimatePresence initial={false}>
            {windowMode === 'pro' && <ProWorkspace key="pro-workspace" />}
          </AnimatePresence>
        </div>

        <CommandPalette />
      </div>
    </BrowserPreviewFrame>
  );
}

export function App() {
  return (
    <MotionConfig reducedMotion="user">
      <ThemeProvider>
        <AetherProvider>
          <AetherShell />
        </AetherProvider>
      </ThemeProvider>
    </MotionConfig>
  );
}

export default App;
