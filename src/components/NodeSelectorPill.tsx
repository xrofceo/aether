import { ChevronDown, Zap } from 'lucide-react';
import { androidHaptic } from '../lib/windowBridge';
import { getLatencyDotColor, useAether } from '../state/AetherContext';

export interface NodeSelectorPillProps {
  onSelectOverride?: () => void;
}

export function NodeSelectorPill({ onSelectOverride }: NodeSelectorPillProps = {}) {
  const {
    activeProfile,
    status,
    windowMode,
    selectingOptimal,
    testingLatency,
    selectOptimalAndConnect,
    setWindowMode,
    setActiveTab,
    setCommandPaletteOpen,
  } = useAether();

  const isConnected = status?.connectionState === 'connected';
  const dotColor = getLatencyDotColor(activeProfile?.latencyMs ?? null);
  const hasCountryCode = Boolean(
    activeProfile?.countryCode && activeProfile.countryCode !== '—',
  );
  const label = activeProfile
    ? hasCountryCode
      ? `${activeProfile.countryCode} · ${activeProfile.city}`
      : activeProfile.name
    : 'No servers';
  const latencyLabel =
    activeProfile
      ? activeProfile.latencyMs !== null
        ? `${activeProfile.latencyMs}ms`
        : '—'
      : 'Import';

  const handleClick = () => {
    androidHaptic();
    if (onSelectOverride) {
      onSelectOverride();
      return;
    }
    if (!activeProfile) {
      setActiveTab('nodes');
      if (windowMode === 'compact') {
        setWindowMode('pro');
      }
      return;
    }
    if (windowMode === 'compact') {
      setActiveTab('nodes');
      setWindowMode('pro');
    } else {
      setCommandPaletteOpen(true);
    }
  };

  return (
    <div className="group mx-5 mb-5 flex h-[42px] shrink-0 items-center justify-between rounded-[10px] border border-[var(--border-rim)] bg-[var(--surface-glass)] px-3.5 transition-colors duration-200 hover:border-[var(--border-rim-bright)] hover:bg-[var(--surface-glass-hover)]">
      <button
        type="button"
        onClick={handleClick}
        aria-label={
          !activeProfile
            ? 'No servers configured, click to open nodes tab and import'
            : windowMode === 'compact'
              ? `Selected node ${label}, click to open nodes list`
              : `Selected node ${label}, click to open quick switcher`
        }
        className="flex min-w-0 flex-1 items-center gap-2.5 text-left focus-visible:outline-none focus-visible:shadow-none"
      >
        <span
          aria-hidden="true"
          className="h-[5.5px] w-[5.5px] shrink-0 rounded-full transition-shadow duration-300"
          style={{
            backgroundColor: dotColor,
            boxShadow:
              isConnected && activeProfile?.latencyMs !== null
                ? `0 0 6px color-mix(in srgb, ${dotColor} 28%, transparent)`
                : undefined,
          }}
        />
        <span className="truncate text-[13.5px] font-normal leading-none tracking-[-0.008em] text-[var(--text-primary)] opacity-90 transition-opacity group-hover:opacity-100">
          {label}
        </span>
      </button>

      <div className="ml-2 flex shrink-0 items-center gap-2">
        {activeProfile && (
          <button
            type="button"
            disabled={selectingOptimal || testingLatency}
            onClick={(e) => {
              e.stopPropagation();
              void selectOptimalAndConnect();
            }}
            title="Выбрать оптимальный по пингу (Auto Best)"
            aria-label="Auto-select optimal server by ping"
            className="inline-flex h-[22px] items-center gap-1 rounded-[5px] px-1.5 text-[10.5px] tracking-[0.02em] text-[var(--text-muted)] transition-colors hover:bg-[var(--surface-glass-active)] hover:text-[var(--accent-color)] disabled:opacity-45"
          >
            <Zap
              aria-hidden="true"
              strokeWidth={1.6}
              className={`h-[10px] w-[10px] ${selectingOptimal ? 'animate-pulse' : ''}`}
            />
            <span>{selectingOptimal ? '...' : 'Auto'}</span>
          </button>
        )}
        <button
          type="button"
          onClick={handleClick}
          tabIndex={-1}
          aria-hidden="true"
          className="flex items-center gap-1.5 focus-visible:shadow-none"
        >
          <span className="tabular-nums text-[12px] leading-none tracking-[0.01em] text-[var(--text-secondary)]">
            {latencyLabel}
          </span>
          <ChevronDown
            strokeWidth={1.25}
            className="h-3.5 w-3.5 text-[var(--text-muted)] transition-colors group-hover:text-[var(--text-primary)]"
          />
        </button>
      </div>
    </div>
  );
}
