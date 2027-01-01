import { useCallback, useEffect, useState } from 'react';
import { AnimatePresence, MotionConfig, motion } from 'framer-motion';
import { CircleDot, Layers, Route, FolderKanban, SlidersHorizontal } from 'lucide-react';
import {
  BrowserPreviewFrame,
  CommandPalette,
  CompactPane,
  Titlebar,
} from './components';
import { ClipboardToast } from './components/ClipboardToast';
import { MiniPill } from './components/MiniPill';
import { QrModal } from './components/QrModal';
import { onAndroidDeepLink } from './api/androidCoreApi';
import { androidHaptic, isAndroidEnv } from './lib/windowBridge';
import { deriveSubscriptionName, parseQrPayload } from './lib/qrScreenScan';
import { ProWorkspace } from './components/pro';
import { useSmartProfilesRunner } from './components/pro/SmartProfilesSection';
import { LocaleProvider, useI18n } from './i18n';
import { AETHER_SPRING_SNAPPY } from './motion/presets';
import { AetherProvider, useAether, type ProTab } from './state/AetherContext';
import { FeaturesProvider, useFeatures } from './state/FeaturesContext';
import { ThemeProvider } from './state/ThemeContext';

function AetherShell() {
  const {
    windowMode,
    setWindowMode,
    toggleWindowMode,
    activeTab,
    setActiveTab,
    commandPaletteOpen,
    setCommandPaletteOpen,
    status,
    liveStats,
    activeProfile,
    groups,
    toggleConnection,
    importProfile,
    addGroup,
    createRouteProfile,
    updateRouteSimple,
    setActiveRouteProfile,
    notify,
  } = useAether();
  const { pauseLabel, qrModal, closeQr, rememberSubscriptionUrl } = useFeatures();
  const { locale } = useI18n();
  const android = isAndroidEnv();
  const [mobileScreen, setMobileScreen] = useState<'home' | 'pro'>('home');

  // Keep Smart Profiles active across Compact, Pro, and Mini Pill views.
  useSmartProfilesRunner();

  const handleImportRaw = useCallback(
    async (raw: string) => {
      const parsed = parseQrPayload(raw);
      if (parsed.kind === 'bundle') {
        const { bundle } = parsed;
        if (bundle.subUrl) {
          await addGroup(
            bundle.name || deriveSubscriptionName(bundle.subUrl),
            bundle.subUrl,
          );
          rememberSubscriptionUrl(groups.length + 1, bundle.subUrl);
        } else if (bundle.nodeUri) {
          await importProfile(bundle.nodeUri);
        }
        if (bundle.routeName && bundle.simple) {
          const created = await createRouteProfile(
            bundle.routeName,
            bundle.defaultOutbound ?? -1,
          );
          if (created) {
            await updateRouteSimple(
              created.id,
              {
                proxy: bundle.simple.proxy,
                direct: bundle.simple.direct,
                block: bundle.simple.block,
                warpBypass: bundle.simple.warpBypass,
              },
              bundle.defaultOutbound ?? -1,
            );
            await setActiveRouteProfile(created.id);
          }
        }
        notify(`Imported bundle: ${bundle.name}`);
        return;
      }

      if (parsed.kind === 'subscription') {
        await addGroup(parsed.name, parsed.url);
        rememberSubscriptionUrl(groups.length + 1, parsed.url);
      } else if (parsed.kind === 'profile') {
        await importProfile(parsed.uri);
      } else {
        await importProfile(raw);
      }
    },
    [
      addGroup,
      createRouteProfile,
      groups.length,
      importProfile,
      notify,
      rememberSubscriptionUrl,
      setActiveRouteProfile,
      updateRouteSimple,
    ],
  );

  useEffect(() => {
    if (!android) return;
    return onAndroidDeepLink((uri) => {
      void handleImportRaw(uri);
    });
  }, [android, handleImportRaw]);

  useEffect(() => {
    if (android) return;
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
  }, [android, commandPaletteOpen, setCommandPaletteOpen, toggleWindowMode]);

  if (android) {
    const isRu = locale === 'ru';
    const navItems: Array<{
      id: 'home' | ProTab;
      label: string;
      icon: typeof CircleDot;
    }> = [
      { id: 'home', label: isRu ? 'Главная' : 'Home', icon: CircleDot },
      { id: 'nodes', label: isRu ? 'Серверы' : 'Nodes', icon: Layers },
      { id: 'routing', label: isRu ? 'Маршруты' : 'Routing', icon: Route },
      { id: 'subscriptions', label: isRu ? 'Подписки' : 'Subs', icon: FolderKanban },
      { id: 'settings', label: isRu ? 'Ещё' : 'More', icon: SlidersHorizontal },
    ];
    const currentNavId =
      mobileScreen === 'home'
        ? 'home'
        : activeTab === 'logs' || activeTab === 'appearance'
          ? 'settings'
          : activeTab;

    return (
      <BrowserPreviewFrame>
        <div className="relative flex h-dvh w-full flex-col overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
          <Titlebar className="absolute top-0 inset-x-0 z-30" />

          <div className="relative flex min-h-0 flex-1 w-full overflow-hidden">
            {mobileScreen === 'home' ? (
              <CompactPane
                onSelectNodePill={() => {
                  setActiveTab('nodes');
                  setMobileScreen('pro');
                }}
              />
            ) : (
              <ProWorkspace />
            )}
          </div>

          <nav
            aria-label="Mobile navigation"
            style={{ paddingBottom: 'max(env(safe-area-inset-bottom), 8px)' }}
            className="relative z-20 flex shrink-0 items-center justify-around border-t border-[var(--border-hairline)] bg-[var(--bg-canvas)]/92 px-2 pt-2 backdrop-blur-xl"
          >
            {navItems.map((item) => {
              const Icon = item.icon;
              const active = currentNavId === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => {
                    androidHaptic();
                    if (item.id === 'home') {
                      setMobileScreen('home');
                    } else {
                      setActiveTab(item.id);
                      setMobileScreen('pro');
                    }
                  }}
                  className={`relative flex min-w-[60px] flex-col items-center gap-1 rounded-[10px] px-2 py-1.5 transition-colors ${
                    active
                      ? 'text-[var(--text-primary)]'
                      : 'text-[var(--text-muted)]'
                  }`}
                >
                  {active && (
                    <motion.span
                      layoutId="mobileNavActivePill"
                      transition={AETHER_SPRING_SNAPPY}
                      className="absolute inset-x-1 top-0 h-[1.5px] rounded-full"
                      style={{ backgroundColor: 'var(--accent-color)' }}
                    />
                  )}
                  <Icon className="h-[18px] w-[18px]" strokeWidth={active ? 1.8 : 1.4} />
                  <span className="text-[10px] leading-none tracking-[0.01em]">
                    {item.label}
                  </span>
                </button>
              );
            })}
          </nav>

          <ClipboardToast onImportRaw={handleImportRaw} />
          <QrModal
            open={qrModal.open}
            initialMode={qrModal.initialMode}
            title={qrModal.title}
            shareLink={qrModal.shareLink}
            onClose={closeQr}
            onImportUri={async (raw) => {
              await handleImportRaw(raw);
              closeQr();
            }}
          />
        </div>
      </BrowserPreviewFrame>
    );
  }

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
        <ClipboardToast onImportRaw={handleImportRaw} />
        <QrModal
          open={qrModal.open}
          initialMode={qrModal.initialMode}
          title={qrModal.title}
          shareLink={qrModal.shareLink}
          onClose={closeQr}
          onImportUri={async (raw) => {
            await handleImportRaw(raw);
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
