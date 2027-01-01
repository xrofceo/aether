import { useState, type ReactNode } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { useAether } from '../../state/AetherContext';
import { useFeatures, type WifiRuleAction } from '../../state/FeaturesContext';
import { useI18n } from '../../i18n';
import {
  checkIpDiagnostics,
  runQuickSpeedtest,
  type IpDiagnosticsDto,
  type SpeedtestResultDto,
} from '../../lib/windowBridge';
import { AETHER_EASE_VELVET, AETHER_SPRING_SNAPPY } from '../../motion/presets';
import { useClipboardWatcherEnabled } from '../ClipboardToast';
import { SmartProfilesSection } from './SmartProfilesSection';

interface HairlineToggleProps {
  checked: boolean;
  onChange: () => void;
  label: string;
  size?: 'sm' | 'md';
  disabled?: boolean;
}

export function HairlineToggle({
  checked,
  onChange,
  label,
  size = 'md',
  disabled = false,
}: HairlineToggleProps) {
  const prefersReducedMotion = Boolean(useReducedMotion());
  const isSm = size === 'sm';
  const trackClass = isSm ? 'w-7 h-4' : 'w-8 h-[18px]';
  const thumbSize = isSm ? 'w-2.5 h-2.5' : 'w-3 h-3';
  const shiftX = isSm ? 12 : 14;

  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={onChange}
      className={`${trackClass} shrink-0 rounded-full relative inline-flex items-center px-[2px] border transition-colors ${
        checked
          ? 'bg-[var(--surface-glass-active)] border-[var(--border-rim-bright)]'
          : 'bg-[var(--surface-glass)] border-[var(--border-rim)] hover:border-[var(--border-rim-bright)]'
      } disabled:opacity-45`}
    >
      <motion.span
        aria-hidden="true"
        animate={{ x: checked ? shiftX : 0 }}
        transition={prefersReducedMotion ? { duration: 0.01 } : AETHER_SPRING_SNAPPY}
        style={checked ? { backgroundColor: 'var(--accent-color)' } : undefined}
        className={`${thumbSize} rounded-full transition-colors ${
          checked ? '' : 'bg-[var(--text-muted)]'
        }`}
      />
    </button>
  );
}

interface SettingRowProps {
  title: string;
  description: string;
  control: ReactNode;
  note?: ReactNode;
}

function SettingRow({ title, description, control, note }: SettingRowProps) {
  return (
    <div className="py-2.5 border-b border-white/[0.04]">
      <div className="flex items-center justify-between gap-6">
        <div className="min-w-0">
          <div className="text-[13px] font-normal text-[#E8E8EE] leading-[1.2]">
            {title}
          </div>
          <div className="text-[11px] text-[#6E6E78] leading-[1.3] mt-0.5">
            {description}
          </div>
        </div>
        <div className="shrink-0 flex items-center gap-4">{control}</div>
      </div>
      {note ? <div className="mt-1.5">{note}</div> : null}
    </div>
  );
}

export function SettingsTab() {
  const {
    status,
    settings,
    elevationPromptFor,
    updateInfo,
    updateProgress,
    checkingUpdate,
    installingUpdate,
    autoCheckUpdates,
    relaunchAsAdmin,
    setModes,
    updateSettings,
    registerWarp,
    restartCore,
    exportBackup,
    restoreBackup,
    checkForUpdates,
    installUpdate,
    setAutoCheckUpdates,
    notify,
  } = useAether();
  const {
    autoFailover,
    setAutoFailover,
    resumeReconnect,
    setResumeReconnect,
    autostartEnabled,
    startMinimized,
    updateAutostart,
    wifiRules,
    currentWifiSsid,
    addWifiRule,
    removeWifiRule,
    pauseLabel,
    pauseFor,
    resumeFromPause,
  } = useFeatures();
  const { locale, setLocale, t } = useI18n();
  const [clipboardWatcherEnabled, setClipboardWatcherEnabled] = useClipboardWatcherEnabled();
  const prefersReducedMotion = Boolean(useReducedMotion());

  const [diagResult, setDiagResult] = useState<IpDiagnosticsDto | null>(null);
  const [diagLoading, setDiagLoading] = useState(false);
  const [speedResult, setSpeedResult] = useState<SpeedtestResultDto | null>(null);
  const [speedLoading, setSpeedLoading] = useState(false);
  const [wifiAction, setWifiAction] = useState<WifiRuleAction>('auto-connect');

  const handleRunDiagnostics = async () => {
    if (diagLoading) return;
    setDiagLoading(true);
    try {
      const res = await checkIpDiagnostics();
      setDiagResult(res);
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Diagnostics failed');
    } finally {
      setDiagLoading(false);
    }
  };

  const handleRunSpeedtest = async () => {
    if (speedLoading) return;
    setSpeedLoading(true);
    try {
      const res = await runQuickSpeedtest();
      setSpeedResult(res);
    } catch (err) {
      notify(err instanceof Error ? err.message : 'Speedtest failed');
    } finally {
      setSpeedLoading(false);
    }
  };

  const [registeringWarp, setRegisteringWarp] = useState(false);
  const [restarting, setRestarting] = useState(false);
  const [backupMode, setBackupMode] = useState<'none' | 'export' | 'restore'>('none');
  const [backupJson, setBackupJson] = useState('');
  const [backupError, setBackupError] = useState<string | null>(null);
  const [restoring, setRestoring] = useState(false);

  const handleRegisterWarp = async () => {
    if (registeringWarp) return;
    setRegisteringWarp(true);
    try {
      await registerWarp();
    } finally {
      setRegisteringWarp(false);
    }
  };

  const handleRestartCore = async () => {
    if (restarting) return;
    setRestarting(true);
    try {
      await restartCore();
    } finally {
      setRestarting(false);
    }
  };

  const handleExport = async () => {
    const json = await exportBackup();
    setBackupJson(json);
    setBackupError(null);
    setBackupMode('export');
    try {
      await navigator.clipboard.writeText(json);
      notify('Snapshot copied to clipboard');
    } catch {
      // Preview stays visible for manual copy
    }
  };

  const handleOpenRestore = () => {
    setBackupJson('');
    setBackupError(null);
    setBackupMode('restore');
  };

  const handleRestore = async () => {
    const trimmed = backupJson.trim();
    if (!trimmed) {
      setBackupError('Paste a backup JSON snapshot first.');
      return;
    }
    try {
      JSON.parse(trimmed);
    } catch {
      setBackupError('Invalid JSON syntax.');
      return;
    }
    setRestoring(true);
    setBackupError(null);
    try {
      await restoreBackup(trimmed);
      setBackupMode('none');
      setBackupJson('');
    } catch {
      setBackupError('Could not restore snapshot.');
    } finally {
      setRestoring(false);
    }
  };

  const tunEnabled = Boolean(status?.modes.tunEnabled);
  const systemProxyEnabled = Boolean(status?.modes.systemProxyEnabled);
  const allowLan = Boolean(status?.modes.allowLan);

  return (
    <div className="flex flex-col flex-1 min-h-full pb-2">
      <SettingRow
        title="TUN Mode"
        description="Virtual network interface for full-system routing"
        control={
          <HairlineToggle
            checked={tunEnabled}
            label="Toggle TUN Mode"
            onChange={() => void setModes({ tunEnabled: !tunEnabled })}
          />
        }
        note={
          elevationPromptFor === 'tun' ? (
            <button
              type="button"
              onClick={() => void relaunchAsAdmin()}
              className="text-[11px] text-[#B89B6A] hover:text-[#E2C99A] transition-colors"
            >
              Requires Admin · Restart Elevated
            </button>
          ) : null
        }
      />

      <SettingRow
        title="System Proxy"
        description="Native Windows HTTP/SOCKS system proxy"
        control={
          <HairlineToggle
            checked={systemProxyEnabled}
            label="Toggle System Proxy"
            onChange={() =>
              void setModes({ systemProxyEnabled: !systemProxyEnabled })
            }
          />
        }
      />

      <SettingRow
        title="Kill Switch"
        description="Block non-tunnel egress if connection drops"
        control={
          <HairlineToggle
            checked={Boolean(settings?.killSwitch)}
            label="Toggle Kill Switch"
            onChange={() =>
              void updateSettings({ killSwitch: !settings?.killSwitch })
            }
          />
        }
        note={
          elevationPromptFor === 'killSwitch' ? (
            <button
              type="button"
              onClick={() => void relaunchAsAdmin()}
              className="text-[11px] text-[#B89B6A] hover:text-[#E2C99A] transition-colors"
            >
              Requires Admin · Restart Elevated
            </button>
          ) : null
        }
      />

      <SettingRow
        title="Allow LAN"
        description="Share mixed inbound listener on the local network"
        control={
          <HairlineToggle
            checked={allowLan}
            label="Toggle Allow LAN"
            onChange={() => void setModes({ allowLan: !allowLan })}
          />
        }
      />

      <SettingRow
        title="Cloudflare WARP"
        description={
          settings?.warpRegistered
            ? settings.warpEndpoint ?? 'Endpoint registered'
            : 'Register an encrypted WireGuard egress endpoint'
        }
        control={
          settings?.warpRegistered ? (
            <HairlineToggle
              checked={Boolean(settings.warpEnabled)}
              label="Toggle Cloudflare WARP"
              onChange={() =>
                void updateSettings({ warpEnabled: !settings.warpEnabled })
              }
            />
          ) : (
            <button
              type="button"
              disabled={registeringWarp}
              onClick={() => void handleRegisterWarp()}
              className="text-[12px] text-[#9A9AA4] hover:text-[#F4F4F6] disabled:text-[#5E5E68] transition-colors"
            >
              {registeringWarp ? 'Registering...' : 'Register'}
            </button>
          )
        }
      />

      <SettingRow
        title="Auto-Connect"
        description="Connect to the last active profile on launch"
        control={
          <HairlineToggle
            checked={Boolean(settings?.autoConnect)}
            label="Toggle Auto-Connect"
            onChange={() =>
              void updateSettings({ autoConnect: !settings?.autoConnect })
            }
          />
        }
      />

      <SettingRow
        title={t.settings.language}
        description="Interface language / Язык интерфейса"
        control={
          <div className="inline-flex rounded-[7px] border border-[var(--border-hairline)] bg-[var(--surface-glass)] p-0.5">
            {(['en', 'ru'] as const).map((code) => (
              <button
                key={code}
                type="button"
                onClick={() => setLocale(code)}
                className={`h-[24px] px-2.5 rounded-[5px] text-[11px] uppercase tracking-[0.06em] transition-colors ${
                  locale === code
                    ? 'bg-[var(--surface-glass-active)] text-[var(--text-primary)]'
                    : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
                }`}
              >
                {code}
              </button>
            ))}
          </div>
        }
      />

      <SettingRow
        title={t.settings.autoFailover}
        description="Automatically switch to the next fastest node if current drops"
        control={
          <HairlineToggle
            checked={autoFailover}
            label="Toggle Auto-Failover"
            onChange={() => setAutoFailover(!autoFailover)}
          />
        }
      />

      <SettingRow
        title={t.settings.resumeReconnect}
        description="Refresh VPN tunnel cleanly after Windows sleep or hibernation"
        control={
          <HairlineToggle
            checked={resumeReconnect}
            label="Toggle Resume Reconnect"
            onChange={() => setResumeReconnect(!resumeReconnect)}
          />
        }
      />

      <SettingRow
        title={t.settings.pauseVpn}
        description={
          pauseLabel
            ? `Paused — auto-resuming in ${pauseLabel}`
            : 'Temporarily pause VPN and auto-reconnect later'
        }
        control={
          pauseLabel ? (
            <button
              type="button"
              onClick={() => void resumeFromPause()}
              style={{ color: 'var(--accent-color)' }}
              className="text-[12px] font-medium hover:opacity-100 opacity-90"
            >
              Resume Now
            </button>
          ) : (
            <div className="flex items-center gap-3">
              {[5, 15, 60].map((m) => (
                <button
                  key={m}
                  type="button"
                  onClick={() => void pauseFor(m)}
                  className="text-[11.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors tabular-nums"
                >
                  {m}m
                </button>
              ))}
            </div>
          )
        }
      />

      <SettingRow
        title={t.settings.autostart}
        description="Launch Aether automatically when signing into Windows"
        control={
          <div className="flex items-center gap-4">
            <button
              type="button"
              onClick={() => void updateAutostart(autostartEnabled, !startMinimized)}
              className={`text-[11px] transition-colors ${
                startMinimized
                  ? 'text-[var(--text-primary)]'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-secondary)]'
              }`}
            >
              {t.settings.startInTray} {startMinimized ? '✓' : ''}
            </button>
            <HairlineToggle
              checked={autostartEnabled}
              label="Toggle Autostart"
              onChange={() => void updateAutostart(!autostartEnabled, startMinimized)}
            />
          </div>
        }
      />

      <SettingRow
        title={t.settings.wifiRules}
        description={
          currentWifiSsid
            ? `Connected Wi-Fi: ${currentWifiSsid}`
            : 'Assign automatic VPN actions per Wi-Fi network'
        }
        control={
          currentWifiSsid ? (
            <div className="flex items-center gap-2">
              <select
                value={wifiAction}
                onChange={(e) => setWifiAction(e.target.value as WifiRuleAction)}
                className="bg-[var(--bg-elevated)] border border-[var(--border-hairline)] rounded-[6px] px-2 py-1 text-[11px] text-[var(--text-primary)]"
              >
                <option value="auto-connect">Auto-Connect</option>
                <option value="full-tun">Full TUN</option>
                <option value="bypass-ru">RU Bypass</option>
                <option value="disconnect">Disconnect</option>
              </select>
              <button
                type="button"
                onClick={() => addWifiRule(currentWifiSsid, wifiAction)}
                className="text-[11.5px] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              >
                + Add
              </button>
            </div>
          ) : (
            <span className="text-[11px] text-[var(--text-dim)]">No Wi-Fi</span>
          )
        }
        note={
          wifiRules.length > 0 ? (
            <div className="flex flex-wrap gap-2">
              {wifiRules.map((rule) => (
                <button
                  key={rule.ssid}
                  type="button"
                  onClick={() => removeWifiRule(rule.ssid)}
                  title="Click to remove rule"
                  className="text-[10.5px] px-2 py-0.5 rounded-[5px] border border-[var(--border-hairline)] text-[var(--text-secondary)] hover:text-[#C06C6C]"
                >
                  {rule.ssid} → {rule.action} ×
                </button>
              ))}
            </div>
          ) : null
        }
      />

      <SettingRow
        title={t.settings.diagnostics}
        description="Compare direct vs tunnel IP, country, leak check & 5 MB speedtest"
        control={
          <div className="flex items-center gap-4">
            <button
              type="button"
              disabled={diagLoading}
              onClick={() => void handleRunDiagnostics()}
              className="text-[12px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:text-[var(--text-dim)] transition-colors"
            >
              {diagLoading ? 'Checking...' : 'Check IP'}
            </button>
            <button
              type="button"
              disabled={speedLoading}
              onClick={() => void handleRunSpeedtest()}
              className="text-[12px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:text-[var(--text-dim)] transition-colors"
            >
              {speedLoading ? 'Testing...' : t.settings.speedtest}
            </button>
          </div>
        }
        note={
          diagResult || speedResult ? (
            <div className="flex flex-wrap gap-x-5 gap-y-1 text-[11px] tabular-nums text-[var(--text-muted)]">
              {diagResult && (
                <>
                  <span>
                    Direct: {diagResult.directIp ?? '—'}
                    {diagResult.directCountry ? ` (${diagResult.directCountry})` : ''}
                  </span>
                  <span>
                    Tunnel: {diagResult.proxyIp ?? '—'}
                    {diagResult.proxyCountry ? ` (${diagResult.proxyCountry})` : ''}
                    {diagResult.latencyMs ? ` · ${diagResult.latencyMs}ms` : ''}
                  </span>
                  {diagResult.dnsLeakWarning && (
                    <span className="text-[#C49B5F]">IP leak detected</span>
                  )}
                </>
              )}
              {speedResult && (
                <span style={{ color: 'var(--accent-color)' }}>
                  ↓ {speedResult.downloadMbps.toFixed(1)} Mbps · {speedResult.latencyMs}ms TTFB
                </span>
              )}
            </div>
          ) : null
        }
      />

      <SettingRow
        title={t.settings.globalHotkeys}
        description="System-wide shortcuts (work even when minimized to tray)"
        control={
          <span className="text-[10.5px] font-mono text-[var(--text-muted)]">
            Ctrl+Alt+V / B / A
          </span>
        }
      />

      <SettingRow
        title={t.settings.updates}
        description={
          installingUpdate && updateProgress
            ? updateProgress.message
            : updateInfo?.statusMessage
              ? `github.com/xrofceo/aether · v${updateInfo.currentVersion} · ${updateInfo.statusMessage}`
              : 'github.com/xrofceo/aether · v0.2.0'
        }
        control={
          <div className="flex items-center gap-4">
            {updateInfo?.updateAvailable && updateInfo.downloadUrl && (
              <button
                type="button"
                disabled={installingUpdate}
                onClick={() => void installUpdate()}
                style={{ color: 'var(--accent-color)' }}
                className="text-[12px] font-medium hover:opacity-100 opacity-90 disabled:opacity-45 transition-opacity"
              >
                {installingUpdate
                  ? `${updateProgress?.percent ?? 0}%`
                  : `Install v${updateInfo.latestVersion}`}
              </button>
            )}
            <button
              type="button"
              disabled={checkingUpdate || installingUpdate}
              onClick={() => void checkForUpdates()}
              className="text-[12px] text-[var(--text-secondary)] hover:text-[var(--text-primary)] disabled:text-[var(--text-dim)] transition-colors"
            >
              {checkingUpdate ? 'Checking...' : 'Check'}
            </button>
            <HairlineToggle
              checked={autoCheckUpdates}
              label="Toggle Auto-check Updates"
              onChange={() => setAutoCheckUpdates(!autoCheckUpdates)}
              size="sm"
            />
          </div>
        }
        note={
          updateProgress &&
          (updateProgress.stage === 'downloading' ||
            updateProgress.stage === 'verifying' ||
            updateProgress.stage === 'installing') ? (
            <div className="w-full h-[2px] bg-[var(--border-hairline)] overflow-hidden rounded-full">
              <div
                className="h-full transition-all duration-150"
                style={{
                  width: `${updateProgress.percent}%`,
                  backgroundColor: 'var(--accent-color)',
                }}
              />
            </div>
          ) : updateProgress?.stage === 'error' ? (
            <p className="text-[11px] text-[#C06C6C]">{updateProgress.message}</p>
          ) : null
        }
      />

      <SettingRow
        title={locale === 'ru' ? 'Автоимпорт из буфера обмена' : 'Clipboard Watcher'}
        description={
          locale === 'ru'
            ? 'Предлагать импорт скопированных ссылок и подписок при возврате в окно'
            : 'Offer to import copied node, subscription, or share links when focused'
        }
        control={
          <HairlineToggle
            checked={clipboardWatcherEnabled}
            onChange={() => setClipboardWatcherEnabled(!clipboardWatcherEnabled)}
            label={locale === 'ru' ? 'Автоимпорт из буфера обмена' : 'Clipboard Watcher'}
          />
        }
      />

      <SmartProfilesSection />

      <SettingRow
        title="Core Maintenance"
        description={status?.coreVersion ?? 'Aether Core'}
        control={
          <button
            type="button"
            disabled={restarting}
            onClick={() => void handleRestartCore()}
            className="text-[12px] text-[#9A9AA4] hover:text-[#F4F4F6] disabled:text-[#5E5E68] transition-colors"
          >
            {restarting ? 'Restarting...' : 'Restart Core'}
          </button>
        }
      />

      <SettingRow
        title="Backups"
        description="Export or restore configuration snapshot JSON"
        control={
          <div className="flex items-center gap-4">
            <button
              type="button"
              onClick={() => void handleExport()}
              className="text-[12px] text-[#9A9AA4] hover:text-[#F4F4F6] transition-colors"
            >
              Export Snapshot
            </button>
            <button
              type="button"
              onClick={handleOpenRestore}
              className="text-[12px] text-[#9A9AA4] hover:text-[#F4F4F6] transition-colors"
            >
              Restore
            </button>
          </div>
        }
      />

      {/* Inline Backup Preview / Restore Drawer */}
      <AnimatePresence>
        {backupMode !== 'none' && (
          <motion.div
            initial={prefersReducedMotion ? { opacity: 0 } : { opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={prefersReducedMotion ? { opacity: 0 } : { opacity: 0, y: -4 }}
            transition={{ duration: 0.2, ease: AETHER_EASE_VELVET }}
            className="py-4 border-b border-white/[0.06]"
          >
            <div className="flex items-center justify-between mb-2">
              <span className="text-[11px] uppercase tracking-[0.08em] text-[#7A7A84]">
                {backupMode === 'export'
                  ? 'Exported Snapshot'
                  : 'Restore Snapshot'}
              </span>
              <button
                type="button"
                onClick={() => {
                  setBackupMode('none');
                  setBackupError(null);
                }}
                className="text-[11.5px] text-[#6E6E78] hover:text-[#F4F4F6] transition-colors"
              >
                Close
              </button>
            </div>
            <textarea
              rows={5}
              readOnly={backupMode === 'export'}
              value={backupJson}
              onChange={(event) => {
                setBackupJson(event.target.value);
                if (backupError) setBackupError(null);
              }}
              placeholder={
                backupMode === 'restore'
                  ? 'Paste backup JSON snapshot here...'
                  : undefined
              }
              className="w-full bg-transparent border-b border-white/[0.12] focus:border-white/[0.28] py-2 font-mono text-[11px] leading-[1.55] text-[#C4C4CE] placeholder:text-[#4E4E58] resize-none selectable focus-visible:shadow-none focus-visible:outline-none"
            />
            {backupError && (
              <p className="text-[11px] text-[#C06C6C] mt-2">{backupError}</p>
            )}
            {backupMode === 'restore' && (
              <div className="flex items-center justify-end gap-5 mt-3">
                <button
                  type="button"
                  onClick={() => {
                    setBackupMode('none');
                    setBackupError(null);
                  }}
                  className="text-[12px] text-[#6E6E78] hover:text-[#C4C4CE] transition-colors"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={restoring}
                  onClick={() => void handleRestore()}
                  className="text-[12px] font-medium text-[#F4F4F6] border-b border-white/[0.32] pb-0.5 transition-colors disabled:text-[#5E5E68]"
                >
                  {restoring ? 'Restoring...' : 'Restore'}
                </button>
              </div>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  );
}
