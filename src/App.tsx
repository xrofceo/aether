import { useEffect } from 'react';
import { AnimatePresence, MotionConfig } from 'framer-motion';
import {
  BrowserPreviewFrame,
  CommandPalette,
  CompactPane,
  Titlebar,
} from './components';
import { MiniPill } from './components/MiniPill';
import { QrModal } from './components/QrModal';
import { parseQrPayload } from './lib/qrScreenScan';
import { ProWorkspace } from './components/pro';
import { LocaleProvider } from './i18n';
import { AetherProvider, useAether } from './state/AetherContext';
import { FeaturesProvider, useFeatures } from './state/FeaturesContext';
import { ThemeProvider } from './state/ThemeContext';

function AetherShell() {
  const {
    windowMode,
    setWindowMode,
    toggleWindowMode,
    commandPaletteOpen,
    setCommandPaletteOpen,
    status,
    liveStats,
    activeProfile,
    groups,
    toggleConnection,
    importProfile,
    addGroup,
  } = useAether();
  const { pauseLabel, qrModal, closeQr, rememberSubscriptionUrl } = useFeatures();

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

  if (windowMode === 'mini') {
    const nodeName = activeProfile
      ? activeProfile.countryCode && activeProfile.countryCode !== '—'
        ? `${activeProfile.countryCode} · ${activeProfile.city}`
        : activeProfile.name
      : 'No server';

    return (
      <BrowserPreviewFrame>
        <MiniPill
          connected={status?.connectionState === 'connected'}
          connecting={status?.connectionState === 'connecting'}
          nodeName={nodeName}
          latencyMs={activeProfile?.latencyMs ?? null}
          downloadBps={liveStats?.traffic.downloadSpeedBps ?? 0}
          pausedLabel={pauseLabel}
          onToggleConnection={() => void toggleConnection()}
          onExpandCompact={() => setWindowMode('compact')}
          onExpandPro={() => setWindowMode('pro')}
        />
      </BrowserPreviewFrame>
    );
  }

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
        <QrModal
          open={qrModal.open}
          initialMode={qrModal.initialMode}
          title={qrModal.title}
          shareLink={qrModal.shareLink}
          onClose={closeQr}
          onImportUri={async (raw) => {
            const parsed = parseQrPayload(raw);
            if (parsed.kind === 'subscription') {
              await addGroup(parsed.name, parsed.url);
              rememberSubscriptionUrl(groups.length + 1, parsed.url);
            } else if (parsed.kind === 'profile') {
              await importProfile(parsed.uri);
            } else {
              await importProfile(raw);
            }
            closeQr();
          }}
        />
      </div>
    </BrowserPreviewFrame>
  );
}

export function App() {
  return (
    <MotionConfig reducedMotion="user">
      <LocaleProvider>
        <ThemeProvider>
          <AetherProvider>
            <FeaturesProvider>
              <AetherShell />
            </FeaturesProvider>
          </AetherProvider>
        </ThemeProvider>
      </LocaleProvider>
    </MotionConfig>
  );
}

export default App;
