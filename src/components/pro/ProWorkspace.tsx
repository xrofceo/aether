import { useState } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import {
  formatSpeedMBs,
  useAether,
  type ProTab,
} from '../../state/AetherContext';
import { useFeatures } from '../../state/FeaturesContext';
import { useI18n } from '../../i18n';
import { TrafficChartPopover } from '../TrafficChartPopover';
import { isAndroidEnv } from '../../lib/windowBridge';
import {
  AETHER_SPRING,
  PRO_PANEL_VARIANTS,
  TAB_CONTENT_VARIANTS,
  TAB_HAIRLINE_TRANSITION,
} from '../../motion/presets';
import { NodesTab } from './NodesTab';
import { RoutingTab } from './RoutingTab';
import { SubscriptionsTab } from './SubscriptionsTab';
import { LogsTab } from './LogsTab';
import { AppearanceTab } from './AppearanceTab';
import { SettingsTab } from './SettingsTab';

const TAB_IDS: ProTab[] = [
  'nodes',
  'routing',
  'subscriptions',
  'logs',
  'appearance',
  'settings',
];

const SUPPORTED_SCHEMES = [
  'vless://',
  'vmess://',
  'trojan://',
  'hysteria2://',
  'hy2://',
  'tuic://',
  'ss://',
  'wg://',
];

export function ProWorkspace() {
  const {
    activeTab,
    setActiveTab,
    status,
    liveStats,
    logs,
    importProfile,
    syncAllSubscriptions,
    clearLogs,
    actionNotice,
    updateInfo,
  } = useAether();
  const { trafficSamples, pauseLabel, resumeFromPause } = useFeatures();
  const { t } = useI18n();
  const prefersReducedMotion = useReducedMotion();
  const android = isAndroidEnv();
  const [syncingAll, setSyncingAll] = useState(false);
  const [chartOpen, setChartOpen] = useState(false);

  const tabLabels: Record<ProTab, string> = {
    nodes: t.tabs.nodes,
    routing: t.tabs.routing,
    subscriptions: t.tabs.subscriptions,
    logs: t.tabs.logs,
    appearance: t.tabs.appearance,
    settings: t.tabs.settings,
  };

  const [importOpen, setImportOpen] = useState(false);
  const [uriValue, setUriValue] = useState('');
  const [uriError, setUriError] = useState<string | null>(null);
  const [importing, setImporting] = useState(false);

  const handleSyncAll = async () => {
    if (syncingAll) return;
    setSyncingAll(true);
    try {
      await syncAllSubscriptions();
    } finally {
      setSyncingAll(false);
    }
  };

  const handlePasteUri = async () => {
    setUriError(null);
    try {
      const text = await navigator.clipboard.readText();
      if (text) setUriValue(text.trim());
    } catch {
      setUriError('Clipboard access unavailable. Paste manually.');
    }
  };

  const handleImportUri = async () => {
    const trimmed = uriValue.trim();
    if (!trimmed) {
      setUriError('Enter a share URI to import.');
      return;
    }
    const lower = trimmed.toLowerCase();
    const isValidScheme = SUPPORTED_SCHEMES.some((scheme) =>
      lower.startsWith(scheme),
    );
    if (!isValidScheme) {
      setUriError(
        'Unsupported link scheme. Use vless, vmess, trojan, hysteria2, tuic, ss, or wg.',
      );
      return;
    }

    setImporting(true);
    setUriError(null);
    try {
      await importProfile(trimmed);
      setUriValue('');
      setImportOpen(false);
    } catch {
      setUriError('Could not parse profile link.');
    } finally {
      setImporting(false);
    }
  };

  const handleCloseImport = () => {
    setImportOpen(false);
    setUriError(null);
  };

  const modeLabel = status?.modes.tunEnabled
    ? 'TUN'
    : status?.modes.systemProxyEnabled
      ? 'SYS'
      : 'DIRECT';
  const modeActive = Boolean(
    status?.modes.tunEnabled || status?.modes.systemProxyEnabled,
  );

  const panelVariants = prefersReducedMotion
    ? {
        hidden: { opacity: 0 },
        visible: { opacity: 1, transition: { duration: 0.16 } },
        exit: { opacity: 0, transition: { duration: 0.12 } },
      }
    : PRO_PANEL_VARIANTS;

  const contentVariants = prefersReducedMotion
    ? {
        hidden: { opacity: 0 },
        visible: { opacity: 1, transition: { duration: 0.14 } },
        exit: { opacity: 0, transition: { duration: 0.1 } },
      }
    : TAB_CONTENT_VARIANTS;

  return (
    <motion.section
      aria-label="Workspace"
      variants={panelVariants}
      initial="hidden"
      animate="visible"
      exit="exit"
      className={`flex-1 min-w-0 h-full bg-[var(--bg-canvas)] flex flex-col relative overflow-hidden ${
        android ? 'pt-[calc(38px+env(safe-area-inset-top))]' : 'pt-[38px] border-l border-[var(--border-hairline)]'
      }`}
    >
      {/* Top Tab Bar */}
      <div className={`shrink-0 border-b border-[var(--border-hairline)] ${
        android ? 'h-[46px] px-4' : 'h-[48px] px-6 min-[1180px]:px-10'
      }`}>
        <div className={`mx-auto flex h-full w-full items-center justify-between gap-2 ${
          android ? '' : 'max-w-[920px] gap-3'
        }`}>
        <div
          role="tablist"
          aria-label="Pro workspace sections"
          className={`flex items-center h-full min-w-0 ${
            android ? 'gap-4 overflow-x-auto no-scrollbar flex-1' : 'gap-5'
          }`}
        >
          {TAB_IDS.map((tabId) => {
            const isActive = activeTab === tabId;
            return (
              <button
                key={tabId}
                type="button"
                role="tab"
                id={`tab-${tabId}`}
                aria-selected={isActive}
                aria-controls={`tabpanel-${tabId}`}
                onClick={() => setActiveTab(tabId)}
                className={`relative h-full flex items-center shrink-0 text-[12.5px] font-[450] tracking-[-0.005em] transition-colors focus-visible:shadow-none focus-visible:text-[var(--text-primary)] ${
                  isActive
                    ? 'text-[var(--text-primary)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'
                }`}
              >
                {tabLabels[tabId]}
                {isActive && (
                  <motion.div
                    layoutId="activeTabIndicator"
                    transition={
                      prefersReducedMotion
                        ? { duration: 0.01 }
                        : TAB_HAIRLINE_TRANSITION
                    }
                    style={{ backgroundColor: 'var(--accent-color)' }}
                    className="absolute bottom-[-1px] left-0 right-0 h-[1.5px]"
                  />
                )}
              </button>
            );
          })}
        </div>

        {/* Right contextual ghost action */}
        <div className="flex items-center shrink-0">
          {activeTab === 'subscriptions' && (
            <button
              type="button"
              disabled={syncingAll}
              onClick={() => void handleSyncAll()}
              className={`text-[12px] font-normal transition-colors ${
                syncingAll
                  ? 'text-[var(--text-dim)]'
                  : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              }`}
            >
              {syncingAll ? 'Syncing...' : 'Sync All'}
            </button>
          )}
          {activeTab === 'logs' && (
            <button
              type="button"
              disabled={logs.length === 0}
              onClick={() => void clearLogs()}
              className="text-[12px] font-normal text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:text-[var(--text-dim)] transition-colors"
            >
              Clear
            </button>
          )}
        </div>
        </div>
      </div>

      {/* Tab Viewport */}
      <div className={`flex-1 min-h-0 overflow-y-auto aether-scroll relative ${
        android ? 'px-4 py-2.5' : 'px-6 py-3 min-[1180px]:px-10 min-[1180px]:py-5'
      }`}>
        <div className={android ? 'min-h-full flex flex-col w-full' : 'min-h-full flex flex-col w-full max-w-[920px] mx-auto'}>
        <AnimatePresence mode="wait">
          <motion.div
            key={activeTab}
            role="tabpanel"
            id={`tabpanel-${activeTab}`}
            aria-labelledby={`tab-${activeTab}`}
            variants={contentVariants}
            initial="hidden"
            animate="visible"
            exit="exit"
            className="min-h-full flex flex-col"
          >
            {activeTab === 'nodes' && (
              <NodesTab onOpenImport={() => setImportOpen(true)} />
            )}
            {activeTab === 'routing' && <RoutingTab />}
            {activeTab === 'subscriptions' && <SubscriptionsTab />}
            {activeTab === 'logs' && <LogsTab />}
            {activeTab === 'appearance' && <AppearanceTab />}
            {activeTab === 'settings' && <SettingsTab />}
          </motion.div>
        </AnimatePresence>
        </div>
      </div>

      {/* Bottom Telemetry Footer */}
      <footer className={`shrink-0 flex items-center text-[11px] tabular-nums relative ${
        android ? 'h-[40px] px-4 border-t border-[var(--border-hairline)]/60' : 'h-[44px] px-6 min-[1180px]:px-10 text-[11.5px]'
      }`}>
        <div className={`mx-auto flex w-full items-center justify-between ${android ? '' : 'max-w-[920px]'}`}>
        <div
          aria-live="polite"
          className="text-[11px] text-[var(--text-muted)] tracking-[0.005em] min-w-0 truncate flex items-center gap-3"
        >
          <AnimatePresence mode="wait">
            {actionNotice ? (
              <motion.span
                key={actionNotice}
                initial={{ opacity: 0, y: prefersReducedMotion ? 0 : 2 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: prefersReducedMotion ? 0 : -2 }}
                transition={{ duration: 0.18 }}
                className="inline-block"
              >
                {actionNotice}
              </motion.span>
            ) : updateInfo?.updateAvailable && updateInfo.latestVersion ? (
              <button
                key="update-badge"
                type="button"
                onClick={() => setActiveTab('settings')}
                style={{ color: 'var(--accent-color)' }}
                className="text-[11px] opacity-80 hover:opacity-100 transition-opacity"
              >
                v{updateInfo.latestVersion} available
              </button>
            ) : null}
          </AnimatePresence>
        </div>

        <div className="flex items-center gap-5 ml-auto shrink-0 relative">
          {pauseLabel && (
            <button
              type="button"
              onClick={() => void resumeFromPause()}
              className="text-[11px] text-[#C49B5F] hover:opacity-100 opacity-90 transition-opacity"
            >
              {t.status.paused} {pauseLabel}
            </button>
          )}
          <TrafficChartPopover
            open={chartOpen}
            onClose={() => setChartOpen(false)}
            samples={trafficSamples}
          />
          <button
            type="button"
            onClick={() => setChartOpen((prev) => !prev)}
            title="Session traffic graph"
            className="flex items-center gap-4 text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors"
          >
            <span>↓ {formatSpeedMBs(liveStats?.traffic.downloadSpeedBps ?? 0)}</span>
            <span>↑ {formatSpeedMBs(liveStats?.traffic.uploadSpeedBps ?? 0)}</span>
          </button>
          <button
            type="button"
            onClick={() => setActiveTab('settings')}
            aria-label={`Network mode ${modeLabel}. Open settings`}
            className={`text-[11px] tracking-[0.04em] transition-colors ${
              modeActive
                ? 'text-[var(--text-primary)] opacity-85 hover:opacity-100'
                : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
            }`}
          >
            {modeLabel}
          </button>
        </div>
        </div>
      </footer>

      {/* Slide-over Import URI Drawer scoped cleanly to the right 600px pane */}
      <AnimatePresence>
        {importOpen && (
          <motion.div
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.16 }}
            className="absolute inset-x-0 top-[38px] bottom-0 z-30 flex items-end bg-[#060608]/68 backdrop-blur-[4px]"
            onClick={handleCloseImport}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.stopPropagation();
                handleCloseImport();
              }
            }}
          >
            <motion.div
              role="dialog"
              aria-modal="true"
              aria-label="Import share URI"
              initial={prefersReducedMotion ? { opacity: 0 } : { y: 28, opacity: 0 }}
              animate={{ y: 0, opacity: 1 }}
              exit={prefersReducedMotion ? { opacity: 0 } : { y: 20, opacity: 0 }}
              transition={AETHER_SPRING}
              onClick={(event) => event.stopPropagation()}
              className="w-full bg-[#0B0B0F] border-t border-[var(--border-rim)] px-8 py-6"
            >
              <div className="flex items-center justify-between mb-2">
                <h3 className="text-[13.5px] font-[450] text-[#F4F4F6] tracking-[-0.008em]">
                  Import URI
                </h3>
                <button
                  type="button"
                  onClick={handleCloseImport}
                  aria-label="Close import drawer"
                  className="text-[14px] text-[#6E6E78] hover:text-[#F4F4F6] transition-colors leading-none px-1"
                >
                  ×
                </button>
              </div>
              <p className="text-[11px] text-[#6E6E78] mb-4">
                vless://, vmess://, trojan://, hysteria2://, tuic://, ss://, wg://
              </p>

              <textarea
                autoFocus
                rows={3}
                value={uriValue}
                onChange={(event) => {
                  setUriValue(event.target.value);
                  if (uriError) setUriError(null);
                }}
                onKeyDown={(event) => {
                  if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
                    event.preventDefault();
                    void handleImportUri();
                  }
                }}
                placeholder="vless://uuid@host:443?security=reality#DE · Frankfurt"
                className="w-full bg-transparent border-b border-white/[0.14] focus:border-white/[0.34] py-2 font-mono text-[11.5px] leading-[1.55] text-[#DCDCE2] placeholder:text-[#4E4E58] resize-none transition-colors selectable focus-visible:shadow-none focus-visible:outline-none"
              />

              {uriError && (
                <p className="text-[11px] text-[#C06C6C] mt-2">{uriError}</p>
              )}

              <div className="flex items-center justify-between mt-5">
                <button
                  type="button"
                  onClick={() => void handlePasteUri()}
                  className="text-[12px] text-[#8E8E98] hover:text-[#F4F4F6] transition-colors"
                >
                  Clipboard Paste
                </button>
                <div className="flex items-center gap-5">
                  <button
                    type="button"
                    onClick={handleCloseImport}
                    className="text-[12px] text-[#6E6E78] hover:text-[#C4C4CE] transition-colors"
                  >
                    Cancel
                  </button>
                  <button
                    type="button"
                    disabled={importing}
                    onClick={() => void handleImportUri()}
                    className="text-[12px] font-medium text-[#F4F4F6] hover:text-white disabled:text-[#5E5E68] border-b border-white/[0.32] hover:border-white/[0.6] pb-0.5 transition-colors"
                  >
                    {importing ? 'Importing...' : 'Import'}
                  </button>
                </div>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </motion.section>
  );
}
