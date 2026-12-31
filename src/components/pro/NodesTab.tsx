import { memo, useMemo, type KeyboardEvent, type MouseEvent } from 'react';
import { motion, useReducedMotion } from 'framer-motion';
import { QrCode, Star } from 'lucide-react';
import { getLatencyDotColor, useAether } from '../../state/AetherContext';
import { useFeatures } from '../../state/FeaturesContext';
import { useTheme } from '../../state/ThemeContext';
import { useI18n } from '../../i18n';
import { isTauriEnv } from '../../lib/windowBridge';
import type { Profile } from '../../api/throneAdapter';
import {
  AETHER_EASE_VELVET,
  ROW_CASCADE_CONTAINER,
  ROW_CASCADE_ITEM,
} from '../../motion/presets';

interface NodeRowProps {
  profile: Profile;
  index: number;
  isSelected: boolean;
  isActiveConnected: boolean;
  isFavorite: boolean;
  testingLatency: boolean;
  compact: boolean;
  onSelect: (profileId: number) => void;
  onToggleFavorite: (profileId: number) => void;
  onShowQr?: (profile: Profile) => void;
  onDelete?: (profileId: number) => void;
  onNavigate: (direction: -1 | 1) => void;
  reducedMotion: boolean;
}

const NodeRow = memo(function NodeRow({
  profile,
  index,
  isSelected,
  isActiveConnected,
  isFavorite,
  testingLatency,
  compact,
  onSelect,
  onToggleFavorite,
  onShowQr,
  onDelete,
  onNavigate,
  reducedMotion,
}: NodeRowProps) {
  const dotColor = getLatencyDotColor(profile.latencyMs);

  // Direct DOM CSS variable update — ZERO React re-renders on mouse move!
  const handleMouseMove = (event: MouseEvent<HTMLDivElement>) => {
    const el = event.currentTarget;
    const rect = el.getBoundingClientRect();
    el.style.setProperty('--mx', `${event.clientX - rect.left}px`);
    el.style.setProperty('--my', `${event.clientY - rect.top}px`);
    el.style.setProperty('--m-op', '1');
  };

  const handleMouseLeave = (event: MouseEvent<HTMLDivElement>) => {
    event.currentTarget.style.setProperty('--m-op', '0');
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      onSelect(profile.id);
    } else if (event.key === 'ArrowDown') {
      event.preventDefault();
      onNavigate(1);
    } else if (event.key === 'ArrowUp') {
      event.preventDefault();
      onNavigate(-1);
    }
  };

  return (
    <motion.div
      role="option"
      tabIndex={0}
      aria-selected={isSelected}
      variants={reducedMotion ? undefined : ROW_CASCADE_ITEM}
      onClick={() => onSelect(profile.id)}
      onKeyDown={handleKeyDown}
      onMouseMove={handleMouseMove}
      onMouseLeave={handleMouseLeave}
      data-node-index={index}
      className={`group grid grid-cols-[minmax(180px,1.35fr)_minmax(110px,1fr)_72px] ${
        compact ? 'h-[38px]' : 'h-[48px]'
      } items-center rounded-[8px] px-2 -mx-2 relative overflow-hidden cursor-pointer transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-rim-bright)] ${
        isSelected ? 'bg-[var(--surface-glass-hover)]' : 'bg-transparent'
      }`}
    >
      {/* Cursor spotlight hover sheen driven purely by CSS variables */}
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 transition-opacity duration-200"
        style={{
          opacity: 'var(--m-op, 0)' as unknown as number,
          background:
            'radial-gradient(160px circle at var(--mx, 50%) var(--my, 50%), rgba(255,255,255,0.045), transparent 70%)',
        }}
      />

      {/* Column 1: status dot + CC · City */}
      <div className="flex items-center gap-3 min-w-0 relative z-10">
        <span
          aria-hidden="true"
          className="w-[5px] h-[5px] rounded-full shrink-0 transition-all duration-300"
          style={{
            backgroundColor: dotColor,
            boxShadow: isActiveConnected
              ? `0 0 6px color-mix(in srgb, ${dotColor} 55%, transparent)`
              : 'none',
          }}
        />
        <span
          className={`text-[13.5px] font-normal leading-[1.2] tracking-[-0.008em] truncate transition-colors ${
            isSelected ? 'text-[#F4F4F6]' : 'text-[#DCDCE2] group-hover:text-[#F4F4F6]'
          }`}
        >
          {profile.name}
        </span>
      </div>

      {/* Column 2: uppercase micro protocol + favorite / QR / remove hover actions */}
      <div className="flex items-center gap-1.5 min-w-0 relative z-10">
        <span className="text-[10px] font-medium tracking-[0.09em] text-[#666670] uppercase leading-none truncate">
          {profile.protocol}
        </span>
        <button
          type="button"
          aria-label={isFavorite ? `Unfavorite ${profile.name}` : `Favorite ${profile.name}`}
          onClick={(event) => {
            event.stopPropagation();
            onToggleFavorite(profile.id);
          }}
          className={`${
            isFavorite ? 'opacity-90 text-[var(--accent-color)]' : 'opacity-0 group-hover:opacity-55 hover:!opacity-100 text-[#8E8E98]'
          } focus-visible:opacity-100 transition-opacity p-0.5`}
        >
          <Star
            className="h-3 w-3"
            strokeWidth={1.6}
            fill={isFavorite ? 'currentColor' : 'none'}
          />
        </button>
        {onShowQr && (
          <button
            type="button"
            aria-label={`Show QR for ${profile.name}`}
            onClick={(event) => {
              event.stopPropagation();
              onShowQr(profile);
            }}
            className="opacity-0 group-hover:opacity-55 hover:!opacity-100 focus-visible:opacity-100 text-[#8E8E98] hover:text-[var(--text-primary)] transition-opacity p-0.5"
          >
            <QrCode className="h-3 w-3" strokeWidth={1.5} />
          </button>
        )}
        {onDelete && (
          <button
            type="button"
            aria-label={`Remove ${profile.name}`}
            onClick={(event) => {
              event.stopPropagation();
              onDelete(profile.id);
            }}
            className="opacity-0 group-hover:opacity-60 hover:!opacity-100 focus-visible:opacity-100 text-[#8E8E98] hover:text-[#C06C6C] transition-opacity text-[13px] leading-none px-1"
          >
            ×
          </button>
        )}
      </div>

      {/* Column 3: right-aligned tabular latency + sweep shimmer */}
      <div className="text-right relative z-10 overflow-hidden py-1">
        {testingLatency && !reducedMotion && (
          <motion.span
            aria-hidden="true"
            initial={{ x: '-130%', opacity: 0 }}
            animate={{ x: '130%', opacity: [0, 0.55, 0] }}
            transition={{
              duration: 0.95,
              repeat: Infinity,
              delay: (index % 8) * 0.08,
              ease: AETHER_EASE_VELVET,
            }}
            className="pointer-events-none absolute inset-y-0 w-10 bg-gradient-to-r from-transparent via-white/[0.16] to-transparent"
          />
        )}
        <span
          className={`text-[12.5px] font-normal tracking-[0.01em] tabular-nums transition-opacity duration-200 ${
            testingLatency ? 'text-[#6E6E78]' : 'text-[#8E8E98]'
          }`}
        >
          {profile.latencyMs === null ? '—' : `${profile.latencyMs}ms`}
        </span>
      </div>
    </motion.div>
  );
});

interface NodesTabProps {
  onOpenImport?: () => void;
}

export function NodesTab({ onOpenImport }: NodesTabProps) {
  const {
    profiles,
    activeProfile,
    status,
    testingLatency,
    selectingOptimal,
    runLatencyTest,
    selectOptimalAndConnect,
    selectProfile,
    deleteProfile,
    setActiveTab,
  } = useAether();
  const { settings: themeSettings } = useTheme();
  const { isFavorite, toggleFavorite, openQrShow, openQrScan } = useFeatures();
  const { t } = useI18n();
  const prefersReducedMotion = Boolean(useReducedMotion());
  const nativeMode = isTauriEnv();
  const isCompactDensity = themeSettings.rowDensity === 'compact';

  // Pin favorites to top while preserving every single profile (never hiding/removing entries)
  const orderedProfiles = useMemo(() => {
    const favs = profiles.filter((p) => isFavorite(p.id));
    const rest = profiles.filter((p) => !isFavorite(p.id));
    return [...favs, ...rest];
  }, [isFavorite, profiles]);

  const handleNavigate = (currentIndex: number, direction: -1 | 1) => {
    const nextIndex = currentIndex + direction;
    if (nextIndex < 0 || nextIndex >= orderedProfiles.length) return;
    const nextEl = document.querySelector<HTMLElement>(
      `[data-node-index="${nextIndex}"]`,
    );
    nextEl?.focus();
  };

  return (
    <div className="flex flex-col flex-1 min-h-full relative">
      {profiles.length === 0 ? (
        <div className="flex-1 flex flex-col items-center justify-center py-16 text-center">
          <div className="w-1.5 h-1.5 rounded-full bg-[#4E4E58] mb-4" aria-hidden="true" />
          <p className="text-[13.5px] font-normal text-[#C8C8D2] tracking-[-0.008em]">
            No servers yet
          </p>
          <p className="text-[11.5px] text-[#5E5E68] mt-1.5 max-w-[260px] leading-[1.45]">
            Import link or subscription
          </p>
          <div className="mt-6 flex items-center gap-6">
            {onOpenImport && (
              <button
                type="button"
                onClick={onOpenImport}
                className="text-[12px] text-[#E8E8EE] hover:text-white border-b border-white/[0.24] hover:border-white/[0.52] pb-0.5 transition-colors"
              >
                Import link
              </button>
            )}
            <button
              type="button"
              onClick={() => setActiveTab('subscriptions')}
              className="text-[12px] text-[#7E7E8A] hover:text-[#E8E8EE] border-b border-white/[0.10] hover:border-white/[0.32] pb-0.5 transition-colors"
            >
              Add subscription
            </button>
          </div>
        </div>
      ) : (
        <>
          {/* Compact inline action strip: zero tab-bar crowding */}
          <div className="flex items-center justify-between pb-2 mb-1 border-b border-[var(--border-hairline)]">
            <span className="text-[11px] text-[var(--text-muted)] tabular-nums">
              {profiles.length} {profiles.length === 1 ? 'server' : 'servers'}
            </span>
            <div className="flex items-center gap-4">
              <button
                type="button"
                disabled={testingLatency || selectingOptimal}
                onClick={() => void selectOptimalAndConnect()}
                title="Пинговать все серверы и подключиться к самому быстрому"
                style={
                  selectingOptimal
                    ? undefined
                    : { color: 'var(--accent-color)' }
                }
                className={`text-[11.5px] font-normal transition-opacity ${
                  selectingOptimal || testingLatency
                    ? 'text-[var(--text-muted)] opacity-55'
                    : 'opacity-85 hover:opacity-100'
                }`}
              >
                {selectingOptimal ? '...' : t.nodes.autoBest}
              </button>
              <button
                type="button"
                disabled={testingLatency || selectingOptimal}
                onClick={() => void runLatencyTest()}
                className={`text-[11.5px] font-normal transition-colors ${
                  testingLatency
                    ? 'text-[var(--text-dim)]'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                {testingLatency && !selectingOptimal ? '...' : t.nodes.testLatency}
              </button>
            </div>
          </div>

          <motion.div
            role="listbox"
            aria-label="VPN nodes"
            variants={prefersReducedMotion ? undefined : ROW_CASCADE_CONTAINER}
            initial={prefersReducedMotion ? false : 'hidden'}
            animate="visible"
            className="flex flex-col"
          >
            {orderedProfiles.map((profile, index) => {
              const isSelected = activeProfile?.id === profile.id;
              const isActiveConnected =
                isSelected && status?.connectionState === 'connected';
              const canDelete = nativeMode
                ? !isActiveConnected
                : Boolean(profile.shareLink);

              return (
                <NodeRow
                  key={profile.id}
                  profile={profile}
                  index={index}
                  isSelected={isSelected}
                  isActiveConnected={isActiveConnected}
                  isFavorite={isFavorite(profile.id)}
                  testingLatency={testingLatency}
                  compact={isCompactDensity}
                  onSelect={(id) => void selectProfile(id)}
                  onToggleFavorite={toggleFavorite}
                  onShowQr={(p) =>
                    openQrShow(
                      p.name,
                      p.shareLink ?? `${p.protocol.toLowerCase()}://${p.address}:${p.port}#${encodeURIComponent(p.name)}`,
                    )
                  }
                  onDelete={canDelete ? (id) => void deleteProfile(id) : undefined}
                  onNavigate={(dir) => handleNavigate(index, dir)}
                  reducedMotion={prefersReducedMotion}
                />
              );
            })}
          </motion.div>

          {onOpenImport && (
            <div className="mt-3 pt-2 flex items-center gap-5">
              <button
                type="button"
                onClick={onOpenImport}
                className="text-[11.5px] text-[#5E5E68] hover:text-[#D0D0D8] transition-colors tracking-[0.01em]"
              >
                + {t.nodes.importUri}
              </button>
              <button
                type="button"
                onClick={openQrScan}
                className="text-[11.5px] text-[#5E5E68] hover:text-[#D0D0D8] transition-colors tracking-[0.01em]"
              >
                + QR
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
}
