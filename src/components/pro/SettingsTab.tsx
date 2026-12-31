import { useState, type ReactNode } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { useAether } from '../../state/AetherContext';
import { AETHER_EASE_VELVET, AETHER_SPRING_SNAPPY } from '../../motion/presets';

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
  const prefersReducedMotion = Boolean(useReducedMotion());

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
        title="Updates"
        description={
          installingUpdate && updateProgress
            ? updateProgress.message
            : updateInfo?.statusMessage
              ? `github.com/xrofceo/aether · v${updateInfo.currentVersion} · ${updateInfo.statusMessage}`
              : 'github.com/xrofceo/aether · v0.1.0'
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
        title="Core Maintenance"
        description={status?.coreVersion ?? 'throne-core'}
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
