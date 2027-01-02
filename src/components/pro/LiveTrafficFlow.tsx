import { useMemo, useState } from 'react';
import { useReducedMotion } from 'framer-motion';
import { Activity } from 'lucide-react';
import type { RouteAction, RouteSimple } from '../../api/coreAdapter';
import { useI18n } from '../../i18n';
import { useAether } from '../../state/AetherContext';

type FlowBucket = RouteAction;

interface FlowGroup {
  id: string;
  label: string;
  ruleToken: string;
  isProcess: boolean;
  count: number;
  bytes: number;
  uploadBytes: number;
  downloadBytes: number;
  bucket: FlowBucket;
  explicitOverride: FlowBucket | null;
}

const MAX_VISIBLE_ROWS = 14;
const ROW_HEIGHT = 48;
const SVG_WIDTH = 160;
const MIN_CANVAS_HEIGHT = 224;

const BUCKET_ORDER: readonly FlowBucket[] = ['proxy', 'direct', 'block'];

const BUCKET_COLORS: Record<FlowBucket, string> = {
  proxy: '#7DD3FC',
  direct: '#34D399',
  block: '#F87171',
};

const BUCKET_BADGE_CLASSES: Record<FlowBucket, string> = {
  proxy: 'border-[#7DD3FC]/30 bg-[#7DD3FC]/12 text-[#7DD3FC]',
  direct: 'border-emerald-400/30 bg-emerald-500/12 text-emerald-300',
  block: 'border-red-400/30 bg-red-500/12 text-red-300',
};

const BUCKET_ACTIVE_SWITCH_CLASSES: Record<FlowBucket, string> = {
  proxy: 'bg-[#7DD3FC]/15 text-[#7DD3FC] font-medium',
  direct: 'bg-emerald-500/15 text-emerald-300 font-medium',
  block: 'bg-red-500/15 text-red-300 font-medium',
};

function formatBytesCompact(bytes: number): string {
  if (bytes <= 0) return '0 B';
  if (bytes >= 1_000_000_000) return `${(bytes / 1_000_000_000).toFixed(1)} GB`;
  if (bytes >= 1_000_000) return `${(bytes / 1_000_000).toFixed(1)} MB`;
  if (bytes >= 1_000) return `${(bytes / 1_000).toFixed(0)} KB`;
  return `${bytes} B`;
}

function extractHost(destination: string): string {
  const trimmed = destination.trim();
  if (!trimmed) return 'unknown';

  if (trimmed.startsWith('http://') || trimmed.startsWith('https://')) {
    try {
      return new URL(trimmed).hostname || trimmed;
    } catch {
      // Fallback to manual parsing below
    }
  }

  if (trimmed.startsWith('[')) {
    const closeIdx = trimmed.indexOf(']');
    if (closeIdx > 1) return trimmed.slice(1, closeIdx);
  }

  const withoutPath = trimmed.split('/')[0] ?? trimmed;
  const lastColon = withoutPath.lastIndexOf(':');
  if (lastColon > 0 && withoutPath.indexOf(':') === lastColon) {
    return withoutPath.slice(0, lastColon);
  }
  return withoutPath;
}

function classifyOutbound(outbound: string): FlowBucket {
  const lower = outbound.trim().toLowerCase();
  if (lower.includes('block') || lower.includes('reject') || lower.includes('drop')) {
    return 'block';
  }
  if (lower.includes('direct') || lower.includes('bypass')) {
    return 'direct';
  }
  return 'proxy';
}

function hasRuleLine(text: string, ruleToken: string): boolean {
  const needle = ruleToken.toLowerCase();
  return text
    .split(/\r?\n/)
    .some((line) => line.trim().toLowerCase() === needle);
}

function getExplicitRuleBucket(
  simple: RouteSimple | undefined,
  ruleToken: string,
): FlowBucket | null {
  if (!simple) return null;
  if (hasRuleLine(simple.block, ruleToken)) return 'block';
  if (hasRuleLine(simple.direct, ruleToken)) return 'direct';
  if (hasRuleLine(simple.proxy, ruleToken)) return 'proxy';
  return null;
}

function stripRuleLine(text: string, ruleToken: string): string {
  const needle = ruleToken.toLowerCase();
  const kept = text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line.length > 0 && line.toLowerCase() !== needle);
  return kept.length > 0 ? `${kept.join('\n')}\n` : '';
}

function appendRuleLine(text: string, ruleToken: string): string {
  const base = stripRuleLine(text, ruleToken);
  return base ? `${base}${ruleToken}\n` : `${ruleToken}\n`;
}

export function LiveTrafficFlow() {
  const { connections, routes, status, updateRouteSimple } = useAether();
  const { locale } = useI18n();
  const prefersReducedMotion = Boolean(useReducedMotion());
  const isRu = locale === 'ru';

  const [hoveredRowId, setHoveredRowId] = useState<string | null>(null);
  const [hoveredBucket, setHoveredBucket] = useState<FlowBucket | null>(null);
  const [updatingId, setUpdatingId] = useState<string | null>(null);

  const activeRoute = useMemo(
    () => routes.find((r) => r.isActive) ?? routes[0] ?? null,
    [routes],
  );

  const { groups, totalHidden, bucketTotals, totalBytes, maxRowBytes } = useMemo(() => {
    const map = new Map<
      string,
      {
        id: string;
        label: string;
        ruleToken: string;
        isProcess: boolean;
        count: number;
        uploadBytes: number;
        downloadBytes: number;
        bucketBytes: Record<FlowBucket, number>;
        bucketCount: Record<FlowBucket, number>;
      }
    >();

    for (const conn of connections) {
      const proc = conn.processName?.trim();
      const isProcess = Boolean(proc);
      const label = proc || extractHost(conn.destination);
      const ruleToken = isProcess ? `processName:${label}` : `domain:${label}`;
      const id = ruleToken.toLowerCase();
      const outBucket = classifyOutbound(conn.outbound);
      const total = conn.downloadBytes + conn.uploadBytes;

      let entry = map.get(id);
      if (!entry) {
        entry = {
          id,
          label,
          ruleToken,
          isProcess,
          count: 0,
          uploadBytes: 0,
          downloadBytes: 0,
          bucketBytes: { proxy: 0, direct: 0, block: 0 },
          bucketCount: { proxy: 0, direct: 0, block: 0 },
        };
        map.set(id, entry);
      }

      entry.count += 1;
      entry.uploadBytes += conn.uploadBytes;
      entry.downloadBytes += conn.downloadBytes;
      entry.bucketBytes[outBucket] += total;
      entry.bucketCount[outBucket] += 1;
    }

    const simple = activeRoute?.simple;
    const allGroups: FlowGroup[] = [];
    const totals: Record<FlowBucket, { count: number; bytes: number }> = {
      proxy: { count: 0, bytes: 0 },
      direct: { count: 0, bytes: 0 },
      block: { count: 0, bytes: 0 },
    };

    let grandBytes = 0;

    for (const entry of map.values()) {
      const explicitOverride = getExplicitRuleBucket(simple, entry.ruleToken);

      let dominant: FlowBucket = 'proxy';
      if (explicitOverride) {
        dominant = explicitOverride;
      } else {
        dominant = BUCKET_ORDER.reduce<FlowBucket>((best, candidate) => {
          if (entry.bucketBytes[candidate] > entry.bucketBytes[best]) return candidate;
          if (
            entry.bucketBytes[candidate] === entry.bucketBytes[best] &&
            entry.bucketCount[candidate] > entry.bucketCount[best]
          ) {
            return candidate;
          }
          return best;
        }, 'proxy');
      }

      const bytes = entry.uploadBytes + entry.downloadBytes;
      grandBytes += bytes;
      totals[dominant].count += entry.count;
      totals[dominant].bytes += bytes;

      allGroups.push({
        id: entry.id,
        label: entry.label,
        ruleToken: entry.ruleToken,
        isProcess: entry.isProcess,
        count: entry.count,
        bytes,
        uploadBytes: entry.uploadBytes,
        downloadBytes: entry.downloadBytes,
        bucket: dominant,
        explicitOverride,
      });
    }

    allGroups.sort((a, b) => b.bytes - a.bytes || b.count - a.count || a.label.localeCompare(b.label));

    const visible = allGroups.slice(0, MAX_VISIBLE_ROWS);
    const maxBytes = visible.reduce((m, g) => Math.max(m, g.bytes), 1);

    return {
      groups: visible,
      totalHidden: Math.max(0, allGroups.length - visible.length),
      bucketTotals: totals,
      totalBytes: grandBytes,
      maxRowBytes: maxBytes,
    };
  }, [activeRoute?.simple, connections]);

  const bucketLabels: Record<FlowBucket, { full: string; short: string }> = {
    proxy: { full: 'VPN', short: 'VPN' },
    direct: { full: isRu ? 'Напрямую' : 'Direct', short: isRu ? 'Напрямую' : 'Direct' },
    block: { full: isRu ? 'Блок' : 'Block', short: isRu ? 'Блок' : 'Block' },
  };

  const handleAssignBucket = async (group: FlowGroup, target: FlowBucket) => {
    if (!activeRoute || updatingId) return;
    setUpdatingId(group.id);
    try {
      const current = activeRoute.simple ?? {
        proxy: '',
        direct: '',
        block: '',
        warpBypass: '',
      };
      const nextSimple: RouteSimple = {
        proxy:
          target === 'proxy'
            ? appendRuleLine(current.proxy, group.ruleToken)
            : stripRuleLine(current.proxy, group.ruleToken),
        direct:
          target === 'direct'
            ? appendRuleLine(current.direct, group.ruleToken)
            : stripRuleLine(current.direct, group.ruleToken),
        block:
          target === 'block'
            ? appendRuleLine(current.block, group.ruleToken)
            : stripRuleLine(current.block, group.ruleToken),
        warpBypass: current.warpBypass,
      };
      await updateRouteSimple(activeRoute.id, nextSimple, activeRoute.defaultOutbound ?? -1);
    } catch {
      // AetherContext surfaces the error notice
    } finally {
      setUpdatingId(null);
    }
  };

  if (connections.length === 0) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center py-14 text-center">
        <Activity className="h-5 w-5 text-[#4E4E58] mb-3" strokeWidth={1.3} />
        <p className="text-[13px] text-[#8A8A94]">
          {isRu ? 'Нет активных потоков трафика.' : 'No live traffic streams.'}
        </p>
        <p className="text-[11.5px] text-[#5E5E68] mt-1.5 max-w-[300px] leading-[1.45]">
          {status?.connectionState === 'connected'
            ? isRu
              ? 'Активные приложения и домены появятся здесь с живыми маршрутами.'
              : 'Active apps and hosts will appear here with live routing paths.'
            : isRu
              ? 'Подключитесь, чтобы увидеть карту маршрутизации в реальном времени.'
              : 'Connect to visualize your routing map in real time.'}
        </p>
      </div>
    );
  }

  const canvasHeight = Math.max(MIN_CANVAS_HEIGHT, groups.length * ROW_HEIGHT);
  const rowOffsetY = groups.length * ROW_HEIGHT < MIN_CANVAS_HEIGHT
    ? (MIN_CANVAS_HEIGHT - groups.length * ROW_HEIGHT) / 2
    : 0;

  const destAnchorsY: Record<FlowBucket, number> = {
    proxy: canvasHeight * 0.2,
    direct: canvasHeight * 0.5,
    block: canvasHeight * 0.8,
  };

  return (
    <div className="flex flex-col flex-1 min-h-0">
      {/* Subtle telemetry header */}
      <div className="flex items-center justify-between gap-4 pb-2.5 mb-2 border-b border-white/[0.04] shrink-0">
        <div className="flex items-center gap-3 text-[11px] text-[#6E6E78] tabular-nums">
          <span className="inline-flex items-center gap-1.5 text-[#9A9AA4]">
            <span
              aria-hidden="true"
              className="h-[5px] w-[5px] rounded-full bg-[#7DD3FC]"
            />
            {isRu
              ? `${connections.length} соед. · ${groups.length} источн.`
              : `${connections.length} streams · ${groups.length} sources`}
          </span>
          <span aria-hidden="true" className="text-[#3E3E46]">·</span>
          <span>{formatBytesCompact(totalBytes)}</span>
        </div>
        <span className="text-[10.5px] text-[#5E5E68] truncate">
          {isRu
            ? 'Клик по сегменту меняет маршрут в 1 нажатие'
            : 'Click a segment to reroute in 1 click'}
        </span>
      </div>

      {/* Flow diagram canvas */}
      <div className="flex-1 min-h-0 overflow-y-auto aether-scroll pr-1">
        <div
          className="relative grid items-center"
          style={{
            gridTemplateColumns: 'minmax(290px, 1.55fr) minmax(84px, 150px) minmax(144px, 0.72fr)',
            minHeight: `${canvasHeight}px`,
          }}
        >
          {/* Left column: active apps / hosts */}
          <div
            className="flex flex-col justify-center"
            style={{ paddingTop: `${rowOffsetY}px`, paddingBottom: `${rowOffsetY}px` }}
          >
            {groups.map((group) => {
              const color = BUCKET_COLORS[group.bucket];
              const isHighlighted =
                hoveredRowId === group.id ||
                (hoveredBucket !== null && hoveredBucket === group.bucket);
              const isDimmed =
                (hoveredRowId !== null && hoveredRowId !== group.id) ||
                (hoveredBucket !== null && hoveredBucket !== group.bucket);
              const isBusy = updatingId === group.id;

              return (
                <div
                  key={group.id}
                  onMouseEnter={() => setHoveredRowId(group.id)}
                  onMouseLeave={() => setHoveredRowId(null)}
                  className={`flex items-center gap-2.5 border-b border-white/[0.035] pr-2 transition-opacity duration-150 ${
                    isDimmed ? 'opacity-40' : 'opacity-100'
                  } ${isHighlighted ? 'border-white/[0.08]' : ''}`}
                  style={{ height: `${ROW_HEIGHT}px` }}
                >
                  <span
                    aria-hidden="true"
                    className="h-[5px] w-[5px] rounded-full shrink-0 transition-opacity"
                    style={{
                      backgroundColor: color,
                      opacity: isHighlighted ? 1 : 0.78,
                    }}
                  />

                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5 min-w-0">
                      <span
                        className="font-mono text-[11.5px] text-[#E0E0E6] truncate leading-[1.2]"
                        title={group.ruleToken}
                      >
                        {group.label}
                      </span>
                      <span
                        className={`inline-flex items-center h-[16px] px-1.5 rounded-[4px] border text-[9.5px] font-medium leading-none tracking-[0.02em] shrink-0 ${BUCKET_BADGE_CLASSES[group.bucket]}`}
                        title={
                          isRu
                            ? `Маршрут: ${bucketLabels[group.bucket].full}`
                            : `Route: ${bucketLabels[group.bucket].full}`
                        }
                      >
                        {bucketLabels[group.bucket].full}
                      </span>
                    </div>
                    <div className="text-[10px] text-[#5E5E68] tabular-nums leading-[1.25] mt-0.5 truncate">
                      {group.count}× · {formatBytesCompact(group.bytes)}
                      <span className="ml-1.5 text-[#4E4E58]">
                        ↓{formatBytesCompact(group.downloadBytes)} ↑{formatBytesCompact(group.uploadBytes)}
                      </span>
                    </div>
                  </div>

                  {/* Compact inline 1-click route switcher */}
                  <div
                    role="group"
                    aria-label={`${isRu ? 'Маршрут для' : 'Route for'} ${group.label}`}
                    className="inline-flex items-center rounded-[6px] border border-white/[0.07] bg-white/[0.02] p-[2px] shrink-0"
                  >
                    {BUCKET_ORDER.map((b) => {
                      const active = group.bucket === b;
                      return (
                        <button
                          key={b}
                          type="button"
                          disabled={!activeRoute || isBusy}
                          onClick={() => void handleAssignBucket(group, b)}
                          className={`h-[18px] px-1.5 rounded-[4px] text-[9.5px] tracking-[0.03em] transition-colors disabled:opacity-50 whitespace-nowrap ${
                            active
                              ? BUCKET_ACTIVE_SWITCH_CLASSES[b]
                              : 'text-[#5E5E68] hover:text-[#B8B8C4]'
                          }`}
                          title={`${group.ruleToken} → ${bucketLabels[b].full}`}
                        >
                          {bucketLabels[b].short}
                        </button>
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>

          {/* Middle column: SVG curved Bezier flow lines */}
          <div className="relative h-full w-full pointer-events-none select-none">
            <svg
              viewBox={`0 0 ${SVG_WIDTH} ${canvasHeight}`}
              preserveAspectRatio="none"
              className="block w-full h-full overflow-visible"
              aria-hidden="true"
            >
              {groups.map((group, idx) => {
                const startY = rowOffsetY + idx * ROW_HEIGHT + ROW_HEIGHT / 2;
                const endY = destAnchorsY[group.bucket];
                const d = `M 0 ${startY} C ${SVG_WIDTH * 0.48} ${startY}, ${SVG_WIDTH * 0.52} ${endY}, ${SVG_WIDTH} ${endY}`;
                const color = BUCKET_COLORS[group.bucket];

                const weight = Math.min(1, Math.max(0, group.bytes / maxRowBytes));
                const isHighlighted =
                  hoveredRowId === group.id ||
                  (hoveredBucket !== null && hoveredBucket === group.bucket);
                const isDimmed =
                  (hoveredRowId !== null && hoveredRowId !== group.id) ||
                  (hoveredBucket !== null && hoveredBucket !== group.bucket);

                const baseOpacity = 0.2 + weight * 0.34;
                const strokeOpacity = isHighlighted
                  ? 0.88
                  : isDimmed
                    ? 0.08
                    : baseOpacity;
                const strokeWidth = isHighlighted ? 1.85 : 1 + weight * 0.9;
                const durSec = Math.max(1.8, 3.6 - weight * 1.4);

                return (
                  <g key={group.id}>
                    <path
                      d={d}
                      fill="none"
                      stroke={color}
                      strokeOpacity={strokeOpacity}
                      strokeWidth={strokeWidth}
                      strokeLinecap="round"
                      style={{ transition: 'stroke-opacity 180ms ease, stroke-width 180ms ease' }}
                    />
                    {!prefersReducedMotion && !isDimmed && (
                      <path
                        d={d}
                        fill="none"
                        stroke={color}
                        strokeOpacity={isHighlighted ? 0.95 : 0.45 + weight * 0.35}
                        strokeWidth={isHighlighted ? 2.1 : 1.35}
                        strokeLinecap="round"
                        strokeDasharray="6 22"
                      >
                        <animate
                          attributeName="stroke-dashoffset"
                          from="28"
                          to="0"
                          dur={`${durSec.toFixed(2)}s`}
                          repeatCount="indefinite"
                        />
                      </path>
                    )}
                    <circle
                      cx={0}
                      cy={startY}
                      r={isHighlighted ? 2.4 : 1.6}
                      fill={color}
                      fillOpacity={isDimmed ? 0.15 : 0.85}
                    />
                    <circle
                      cx={SVG_WIDTH}
                      cy={endY}
                      r={isHighlighted ? 2.6 : 1.8}
                      fill={color}
                      fillOpacity={isDimmed ? 0.15 : 0.85}
                    />
                  </g>
                );
              })}
            </svg>
          </div>

          {/* Right column: 3 minimal destination pills */}
          <div className="relative h-full w-full">
            {BUCKET_ORDER.map((b) => {
              const color = BUCKET_COLORS[b];
              const totals = bucketTotals[b];
              const pct = totalBytes > 0 ? Math.round((totals.bytes / totalBytes) * 100) : 0;
              const isHighlighted = hoveredBucket === b;
              const isDimmed = hoveredBucket !== null && hoveredBucket !== b;

              return (
                <button
                  key={b}
                  type="button"
                  onMouseEnter={() => setHoveredBucket(b)}
                  onMouseLeave={() => setHoveredBucket(null)}
                  className={`absolute left-2 right-0 -translate-y-1/2 flex items-center justify-between gap-2.5 h-[42px] px-3 rounded-[9px] border bg-white/[0.015] text-left transition-all duration-150 ${
                    isHighlighted
                      ? 'border-white/[0.2] bg-white/[0.04]'
                      : 'border-white/[0.07] hover:border-white/[0.15]'
                  } ${isDimmed ? 'opacity-45' : 'opacity-100'}`}
                  style={{ top: `${destAnchorsY[b]}px` }}
                >
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span
                        aria-hidden="true"
                        className="h-[6px] w-[6px] rounded-full shrink-0"
                        style={{
                          backgroundColor: color,
                          opacity: totals.count > 0 ? 1 : 0.35,
                        }}
                      />
                      <span
                        className={`inline-flex items-center h-[17px] px-1.5 rounded-[4px] border text-[10.5px] font-medium leading-none tracking-[0.01em] truncate ${BUCKET_BADGE_CLASSES[b]}`}
                      >
                        {bucketLabels[b].full}
                      </span>
                    </div>
                    <div className="text-[10px] text-[#5E5E68] tabular-nums pl-[12px] mt-0.5 truncate">
                      {isRu ? `${totals.count} соед.` : `${totals.count} conn`}
                      {totals.bytes > 0 ? ` · ${pct}%` : ''}
                    </div>
                  </div>
                  <span className="text-[11px] font-mono text-[#9A9AA4] tabular-nums shrink-0">
                    {formatBytesCompact(totals.bytes)}
                  </span>
                </button>
              );
            })}
          </div>
        </div>

        {totalHidden > 0 && (
          <p className="mt-2 pt-2 border-t border-white/[0.04] text-[10.5px] text-[#5E5E68] text-right tabular-nums">
            {isRu
              ? `И ещё ${totalHidden} менее активных источников`
              : `+ ${totalHidden} lower-traffic sources`}
          </p>
        )}
      </div>
    </div>
  );
}
