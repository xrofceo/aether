import { memo, useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { motion, useReducedMotion } from 'framer-motion';
import { QrCode, Star } from 'lucide-react';
import { getCoreAdapter } from '../../api';
import { getLatencyDotColor, useAether } from '../../state/AetherContext';
import { useFeatures } from '../../state/FeaturesContext';
import { useTheme } from '../../state/ThemeContext';
import { useI18n } from '../../i18n';
import { androidCall, isAndroidEnv, isTauriEnv } from '../../lib/windowBridge';
import type { Profile } from '../../api/coreAdapter';
import { PingSparkline, computeJitterAndLoss } from './PingSparkline';
import {
  AETHER_EASE_VELVET,
  ROW_CASCADE_CONTAINER,
  ROW_CASCADE_ITEM,
} from '../../motion/presets';

const PING_HISTORY_KEY = 'aether.pingHistory.v1';
const MAX_PING_SAMPLES = 20;
const THROUGHPUT_BYTES = 2_000_000;
const TUNNEL_SETTLE_MS = 1200;

interface ProxyThroughputDto {
  downloadMbps: number;
  durationMs: number;
  bytesDownloaded: number;
  error: string | null;
}

interface ThroughputResult {
  mbps: number;
  error: string | null;
}

type PingHistoryMap = Record<number, number[]>;

function loadPingHistory(): PingHistoryMap {
  try {
    const raw = window.localStorage.getItem(PING_HISTORY_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    const result: PingHistoryMap = {};
    for (const [k, v] of Object.entries(parsed)) {
      const id = Number(k);
      if (!Number.isFinite(id) || !Array.isArray(v)) continue;
      result[id] = v
        .filter((n): n is number => typeof n === 'number' && Number.isFinite(n))
        .slice(-MAX_PING_SAMPLES);
    }
    return result;
  } catch {
    return {};
  }
}

function savePingHistory(history: PingHistoryMap): void {
  try {
    window.localStorage.setItem(PING_HISTORY_KEY, JSON.stringify(history));
  } catch {
    // Ignore storage quota errors
  }
}

function formatMbps(mbps: number, isRu: boolean): string {
  const value = mbps >= 100 ? Math.round(mbps) : Math.round(mbps * 10) / 10;
  return isRu ? `${value} Мб/с` : `${value} Mb/s`;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => {
    window.setTimeout(resolve, ms);
  });
}

interface NodeRowProps {
  profile: Profile;
  index: number;
  isSelected: boolean;
  isActiveConnected: boolean;
  isFavorite: boolean;
  testingLatency: boolean;
  compact: boolean;
  pingHistory: number[];
  throughput?: ThroughputResult;
  isRu: boolean;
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
  pingHistory,
  throughput,
  isRu,
  onSelect,
  onToggleFavorite,
  onShowQr,
  onDelete,
  onNavigate,
  reducedMotion,
}: NodeRowProps) {
  const dotColor = getLatencyDotColor(profile.latencyMs);
  const hasSparkline = pingHistory.length >= 2;
  const jitterHint = useMemo(() => {
    if (!hasSparkline) return undefined;
    const stats = computeJitterAndLoss(pingHistory);
    if (stats.jitter === null && stats.lossPct === 0) return undefined;
    const unit = isRu ? 'мс' : 'ms';
    return isRu
      ? `джиттер ${stats.jitter ?? '—'}${unit} · потери ${stats.lossPct}%`
      : `jitter ${stats.jitter ?? '—'}${unit} · loss ${stats.lossPct}%`;
  }, [hasSparkline, isRu, pingHistory]);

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
      className={`group grid grid-cols-[minmax(160px,1.25fr)_minmax(96px,0.9fr)_minmax(72px,auto)] ${
        compact ? 'h-[38px]' : 'h-[48px]'
      } items-center gap-2 rounded-[8px] px-2 -mx-2 relative overflow-hidden cursor-pointer transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[var(--border-rim-bright)] ${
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

      {/* Column 3: optional throughput badge + sparkline + right-aligned tabular latency */}
      <div
        className="flex items-center justify-end gap-2.5 relative z-10 overflow-hidden py-1 shrink-0"
        title={jitterHint}
      >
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
        {throughput && (
          <span
            title={throughput.error ?? undefined}
            className={`text-[10.5px] font-normal tracking-[0.01em] tabular-nums whitespace-nowrap ${
              throughput.error
                ? 'text-[#C06C6C]/80'
                : 'text-[#4EA885]/90'
            }`}
          >
            {throughput.error ? 'err' : formatMbps(throughput.mbps, isRu)}
          </span>
        )}
        {hasSparkline && (
          <PingSparkline samples={pingHistory} className="opacity-80 group-hover:opacity-100 transition-opacity" />
        )}
        <span
          className={`text-[12.5px] font-normal tracking-[0.01em] tabular-nums min-w-[42px] text-right transition-opacity duration-200 ${
            testingLatency ? 'text-[#6E6E78]' : 'text-[#8E8E98]'
          }`}
        >
          {profile.latencyMs === null
            ? '—'
            : profile.latencyMs <= 0
              ? isRu
                ? 'тайм.'
                : 'timeout'
              : `${profile.latencyMs}ms`}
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
    notify,
  } = useAether();
  const { settings: themeSettings } = useTheme();
  const { isFavorite, toggleFavorite, openQrShow, openQrScan } = useFeatures();
  const { t, locale } = useI18n();
  const isRu = locale === 'ru';
  const prefersReducedMotion = Boolean(useReducedMotion());
  const nativeMode = isTauriEnv() || isAndroidEnv();
  const isCompactDensity = themeSettings.rowDensity === 'compact';
  const api = useMemo(() => getCoreAdapter(), []);

  const [pingHistory, setPingHistory] = useState<PingHistoryMap>(loadPingHistory);
  const [benchmarking, setBenchmarking] = useState(false);
  const [benchmarkProgress, setBenchmarkProgress] = useState<{
    current: number;
    total: number;
  } | null>(null);
  const [throughputMap, setThroughputMap] = useState<Record<number, ThroughputResult>>({});

  const prevTestingRef = useRef<boolean>(testingLatency);
  const prevLatenciesRef = useRef<Record<number, number | null>>({});
  const cancelBenchmarkRef = useRef(false);
  const mountedRef = useRef(true);

  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
      cancelBenchmarkRef.current = true;
    };
  }, []);

  // Seed initial sample once for nodes that already have a ping so the first test reveals sparklines.
  useEffect(() => {
    setPingHistory((prev) => {
      let changed = false;
      const next: PingHistoryMap = { ...prev };
      for (const p of profiles) {
        if (p.latencyMs !== null && (!next[p.id] || next[p.id].length === 0)) {
          next[p.id] = [p.latencyMs];
          changed = true;
        }
      }
      if (changed) savePingHistory(next);
      return changed ? next : prev;
    });
  }, [profiles]);

  // Record a ping sample whenever a latency sweep completes (testingLatency: true -> false).
  useEffect(() => {
    const wasTesting = prevTestingRef.current;
    prevTestingRef.current = testingLatency;

    if (wasTesting && !testingLatency) {
      setPingHistory((prev) => {
        let changed = false;
        const next: PingHistoryMap = { ...prev };
        for (const p of profiles) {
          if (p.latencyMs === null) continue;
          const arr = next[p.id] ? [...next[p.id], p.latencyMs] : [p.latencyMs];
          next[p.id] = arr.slice(-MAX_PING_SAMPLES);
          prevLatenciesRef.current[p.id] = p.latencyMs;
          changed = true;
        }
        if (changed) savePingHistory(next);
        return changed ? next : prev;
      });
    } else if (!testingLatency) {
      // Capture direct latency changes outside sweeps (avoiding initial mount dupes).
      const prevMap = prevLatenciesRef.current;
      const updates: Array<{ id: number; ms: number }> = [];
      for (const p of profiles) {
        const hadPrev = p.id in prevMap;
        const prevVal = prevMap[p.id];
        prevMap[p.id] = p.latencyMs;
        if (hadPrev && p.latencyMs !== null && prevVal !== p.latencyMs) {
          updates.push({ id: p.id, ms: p.latencyMs });
        }
      }
      if (updates.length > 0) {
        setPingHistory((prev) => {
          const next: PingHistoryMap = { ...prev };
          for (const u of updates) {
            const arr = next[u.id] ? [...next[u.id], u.ms] : [u.ms];
            next[u.id] = arr.slice(-MAX_PING_SAMPLES);
          }
          savePingHistory(next);
          return next;
        });
      }
    }
  }, [profiles, testingLatency]);

  const handleBenchmark = useCallback(async () => {
    if (benchmarking) {
      cancelBenchmarkRef.current = true;
      return;
    }
    if (testingLatency || selectingOptimal || profiles.length === 0) return;

    cancelBenchmarkRef.current = false;
    setBenchmarking(true);
    setBenchmarkProgress({ current: 0, total: Math.min(5, profiles.length) });

    try {
      let currentProfiles = profiles;
      const hasRecentPing = currentProfiles.some(
        (p) => p.latencyMs !== null && p.latencyMs > 0,
      );
      if (!hasRecentPing) {
        await runLatencyTest();
        if (cancelBenchmarkRef.current || !mountedRef.current) return;
        currentProfiles = await api.listProfiles();
      }

      const candidates = currentProfiles
        .filter((p) => p.latencyMs !== null && p.latencyMs > 0)
        .sort((a, b) => (a.latencyMs ?? 99999) - (b.latencyMs ?? 99999))
        .slice(0, 5);

      if (candidates.length === 0) {
        notify(isRu ? 'Нет доступных серверов' : 'No reachable servers found');
        return;
      }

      const results: Array<{ profile: Profile; mbps: number }> = [];

      for (let i = 0; i < candidates.length; i += 1) {
        if (cancelBenchmarkRef.current || !mountedRef.current) break;
        const node = candidates[i];
        setBenchmarkProgress({ current: i + 1, total: candidates.length });

        if (nativeMode) {
          try {
            await api.connect(node.id);
            await sleep(TUNNEL_SETTLE_MS);
            if (cancelBenchmarkRef.current || !mountedRef.current) break;

            const probe = isAndroidEnv()
              ? await androidCall<ProxyThroughputDto>('probeProxyThroughput', {
                  bytes: THROUGHPUT_BYTES,
                })
              : await invoke<ProxyThroughputDto>('probe_proxy_throughput', {
                  port: null,
                  bytes: THROUGHPUT_BYTES,
                });

            if (probe.error || probe.downloadMbps <= 0) {
              setThroughputMap((prev) => ({
                ...prev,
                [node.id]: { mbps: 0, error: probe.error ?? 'Probe failed' },
              }));
            } else {
              setThroughputMap((prev) => ({
                ...prev,
                [node.id]: { mbps: probe.downloadMbps, error: null },
              }));
              results.push({ profile: node, mbps: probe.downloadMbps });
            }
          } catch (err) {
            const msg = err instanceof Error ? err.message : 'Probe failed';
            setThroughputMap((prev) => ({
              ...prev,
              [node.id]: { mbps: 0, error: msg },
            }));
          }
        } else {
          await sleep(520 + Math.random() * 240);
          if (cancelBenchmarkRef.current || !mountedRef.current) break;
          const lat = Math.max(20, node.latencyMs ?? 80);
          const simulated =
            Math.round(
              Math.max(22, Math.min(480, (3200 / lat) * (0.72 + Math.random() * 0.65))) * 10,
            ) / 10;
          setThroughputMap((prev) => ({
            ...prev,
            [node.id]: { mbps: simulated, error: null },
          }));
          results.push({ profile: node, mbps: simulated });
        }
      }

      if (cancelBenchmarkRef.current) {
        notify(isRu ? 'Замер отменён' : 'Speed test cancelled');
        return;
      }

      if (results.length > 0 && mountedRef.current) {
        results.sort((a, b) => b.mbps - a.mbps);
        const best = results[0];
        await api.connect(best.profile.id);
        notify(
          isRu
            ? `Самый быстрый: ${best.profile.name} · ${formatMbps(best.mbps, true)}`
            : `Fastest: ${best.profile.name} · ${formatMbps(best.mbps, false)}`,
        );
      } else {
        notify(isRu ? 'Не удалось измерить скорость' : 'Throughput probe failed');
      }
    } finally {
      if (mountedRef.current) {
        setBenchmarking(false);
        setBenchmarkProgress(null);
      }
    }
  }, [
    api,
    benchmarking,
    isRu,
    nativeMode,
    notify,
    profiles,
    runLatencyTest,
    selectingOptimal,
    testingLatency,
  ]);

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
              {benchmarking ? (
                <button
                  type="button"
                  onClick={() => void handleBenchmark()}
                  title={isRu ? 'Нажмите для отмены замера' : 'Click to cancel speed test'}
                  className="text-[11.5px] font-normal tabular-nums text-[var(--text-secondary)] hover:text-[#C06C6C] transition-colors"
                >
                  {isRu
                    ? `Замер ${benchmarkProgress?.current ?? 0}/${benchmarkProgress?.total ?? 5} · ×`
                    : `Testing ${benchmarkProgress?.current ?? 0}/${benchmarkProgress?.total ?? 5} · ×`}
                </button>
              ) : (
                <button
                  type="button"
                  disabled={testingLatency || selectingOptimal}
                  onClick={() => void handleBenchmark()}
                  title={
                    isRu
                      ? 'Измерить скорость топ-5 серверов и выбрать самый быстрый'
                      : 'Benchmark top 5 lowest-latency servers and connect to the fastest'
                  }
                  className={`text-[11.5px] font-normal transition-colors ${
                    testingLatency || selectingOptimal
                      ? 'text-[var(--text-dim)]'
                      : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {isRu ? 'Замер' : 'Speed'}
                </button>
              )}
              <button
                type="button"
                disabled={testingLatency || selectingOptimal || benchmarking}
                onClick={() => void selectOptimalAndConnect()}
                title="Пинговать все серверы и подключиться к самому быстрому"
                style={
                  selectingOptimal
                    ? undefined
                    : { color: 'var(--accent-color)' }
                }
                className={`text-[11.5px] font-normal transition-opacity ${
                  selectingOptimal || testingLatency || benchmarking
                    ? 'text-[var(--text-muted)] opacity-55'
                    : 'opacity-85 hover:opacity-100'
                }`}
              >
                {selectingOptimal ? '...' : t.nodes.autoBest}
              </button>
              <button
                type="button"
                disabled={testingLatency || selectingOptimal || benchmarking}
                onClick={() => void runLatencyTest()}
                className={`text-[11.5px] font-normal transition-colors ${
                  testingLatency || benchmarking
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
                  pingHistory={pingHistory[profile.id] ?? []}
                  throughput={throughputMap[profile.id]}
                  isRu={isRu}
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
