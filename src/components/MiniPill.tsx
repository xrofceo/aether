import { Maximize2, PanelRightOpen, Power } from 'lucide-react';
import { useI18n } from '../i18n';

export interface MiniPillProps {
  connected: boolean;
  connecting: boolean;
  nodeName: string;
  latencyMs: number | null;
  downloadBps: number;
  pausedLabel?: string | null;
  onToggleConnection: () => void;
  onExpandCompact: () => void;
  onExpandPro: () => void;
}

function getStatusDotColor(
  connected: boolean,
  connecting: boolean,
  latencyMs: number | null,
  paused: boolean,
): string {
  if (paused) return 'var(--status-mid)';
  if (connecting) return 'var(--status-mid)';
  if (!connected) return 'var(--status-idle)';
  if (latencyMs === null) return 'var(--status-low)';
  if (latencyMs < 100) return 'var(--status-low)';
  if (latencyMs < 220) return 'var(--status-mid)';
  return 'var(--status-high)';
}

function formatCompactSpeed(bps: number): string {
  if (!Number.isFinite(bps) || bps <= 0) return '0 B/s';
  if (bps >= 1_000_000_000) return `${(bps / 1_000_000_000).toFixed(1)} GB/s`;
  if (bps >= 1_000_000) return `${(bps / 1_000_000).toFixed(1)} MB/s`;
  if (bps >= 1_000) return `${(bps / 1_000).toFixed(0)} KB/s`;
  return `${Math.round(bps)} B/s`;
}

export function MiniPill({
  connected,
  connecting,
  nodeName,
  latencyMs,
  downloadBps,
  pausedLabel,
  onToggleConnection,
  onExpandCompact,
  onExpandPro,
}: MiniPillProps) {
  const { t } = useI18n();
  const isPaused = Boolean(pausedLabel);
  const dotColor = getStatusDotColor(connected, connecting, latencyMs, isPaused);
  const displayName = nodeName.trim() || t.miniPill.noServer;
  const pingText = latencyMs !== null ? `${Math.round(latencyMs)}ms` : '—';
  const speedText = isPaused
    ? pausedLabel ?? t.miniPill.paused
    : connecting
      ? t.miniPill.connecting
      : formatCompactSpeed(downloadBps);

  return (
    <div
      data-tauri-drag-region
      role="region"
      aria-label="Aether mini controller"
      className="drag-region flex h-[44px] w-[280px] select-none items-center gap-2 rounded-[12px] border border-[var(--border-rim)] bg-[var(--bg-elevated)]/92 pl-3 pr-1.5 backdrop-blur-xl"
      style={{
        boxShadow: '0 10px 30px rgba(0, 0, 0, 0.42), inset 0 1px 0 rgba(255, 255, 255, 0.04)',
      }}
    >
      {/* Status dot */}
      <span
        aria-hidden="true"
        className={`h-[6px] w-[6px] shrink-0 rounded-full transition-colors duration-200 ${
          connecting ? 'animate-pulse' : ''
        }`}
        style={{
          backgroundColor: dotColor,
          boxShadow:
            connected && !isPaused
              ? `0 0 8px color-mix(in srgb, ${dotColor} 45%, transparent)`
              : undefined,
        }}
      />

      {/* Node name + ping & speed */}
      <div
        data-tauri-drag-region
        className="pointer-events-none flex min-w-0 flex-1 flex-col justify-center gap-[2px]"
      >
        <span className="truncate text-[12px] font-medium leading-none tracking-[-0.01em] text-[var(--text-primary)]">
          {displayName}
        </span>
        <span className="tabular-nums flex items-center gap-1.5 text-[10.5px] leading-none text-[var(--text-secondary)]">
          <span>{pingText}</span>
          <span aria-hidden="true" className="text-[var(--text-dim)]">
            ·
          </span>
          <span className="truncate text-[var(--text-muted)]">{speedText}</span>
        </span>
      </div>

      {/* Controls */}
      <div className="no-drag flex shrink-0 items-center gap-0.5">
        <button
          type="button"
          onClick={onToggleConnection}
          disabled={connecting}
          aria-label={connected ? t.miniPill.disconnect : t.miniPill.connect}
          aria-pressed={connected}
          title={connected ? t.miniPill.disconnect : t.miniPill.connect}
          className={`no-drag flex h-[28px] w-[28px] items-center justify-center rounded-[8px] border transition-colors duration-150 focus-visible:outline-none disabled:opacity-55 ${
            connected
              ? 'border-[var(--border-rim-bright)] bg-[var(--surface-glass-active)] text-[var(--accent-color)] hover:bg-[var(--surface-glass-hover)]'
              : 'border-transparent bg-transparent text-[var(--text-secondary)] hover:border-[var(--border-hairline)] hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)]'
          }`}
        >
          <Power
            aria-hidden="true"
            strokeWidth={1.7}
            className={`h-[13px] w-[13px] ${connecting ? 'animate-pulse' : ''}`}
          />
        </button>

        <button
          type="button"
          onClick={onExpandCompact}
          aria-label={t.miniPill.expandCompact}
          title={t.miniPill.expandCompact}
          className="no-drag flex h-[26px] w-[24px] items-center justify-center rounded-[7px] text-[var(--text-muted)] transition-colors duration-150 hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)] focus-visible:outline-none"
        >
          <Maximize2 aria-hidden="true" strokeWidth={1.5} className="h-[11.5px] w-[11.5px]" />
        </button>

        <button
          type="button"
          onClick={onExpandPro}
          aria-label={t.miniPill.expandPro}
          title={t.miniPill.expandPro}
          className="no-drag flex h-[26px] w-[24px] items-center justify-center rounded-[7px] text-[var(--text-muted)] transition-colors duration-150 hover:bg-[var(--surface-glass-hover)] hover:text-[var(--text-primary)] focus-visible:outline-none"
        >
          <PanelRightOpen aria-hidden="true" strokeWidth={1.5} className="h-[12px] w-[12px]" />
        </button>
      </div>
    </div>
  );
}
