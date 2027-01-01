import { useMemo } from 'react';
import { AnimatePresence, motion, useReducedMotion } from 'framer-motion';
import { useAether } from '../state/AetherContext';
import { useTheme, type HeroVisualId } from '../state/ThemeContext';
import { AETHER_EASE_VELVET } from '../motion/presets';

type FlowKind = 'proxy' | 'direct' | 'block';

interface FlowAppItem {
  key: string;
  label: string;
  kind: FlowKind;
  bytes: number;
  count: number;
}

const FLOW_COLOR: Record<FlowKind, string> = {
  proxy: '#7DD3FC',
  direct: '#4EA885',
  block: '#C06C6C',
};

function classifyOutbound(outbound: string): FlowKind {
  const lower = outbound.trim().toLowerCase();
  if (lower.includes('direct') || lower.includes('bypass') || lower === 'freedom') {
    return 'direct';
  }
  if (lower.includes('block') || lower.includes('reject') || lower === 'blackhole') {
    return 'block';
  }
  return 'proxy';
}

function cleanAppLabel(raw: string): string {
  const trimmed = raw.trim().replace(/\.exe$/i, '');
  if (!trimmed) return 'App';
  if (trimmed.length <= 13) return trimmed;
  return `${trimmed.slice(0, 12)}…`;
}

function extractHost(destination: string): string {
  const trimmed = destination.trim();
  if (!trimmed) return 'network';
  if (trimmed.startsWith('[')) {
    return trimmed.slice(1).split(']')[0] || trimmed;
  }
  const idx = trimmed.lastIndexOf(':');
  return idx > 0 ? trimmed.slice(0, idx) : trimmed;
}

interface SlotCoord {
  side: 'left' | 'right';
  xPct: number;
  yPct: number;
  txPct: number;
  tyPct: number;
  /** Optional Bezier curve midpoint bend for flowing along the sculpture silhouette. */
  bendY?: number;
}

/**
 * Tailored pill & flow-target anchor coordinates for ALL 9 hero visual modes (+ none),
 * so active app traffic streams curve directly into the actual glass geometry.
 */
const MODE_SLOTS: Record<HeroVisualId, SlotCoord[]> = {
  // Diagonal S-ribbon (0: Glass, 1: Chrome, 2: Prism)
  'glass-ribbon': [
    { side: 'left', xPct: 16, yPct: 26, txPct: 36, tyPct: 50, bendY: 10 },
    { side: 'right', xPct: 84, yPct: 18, txPct: 68, tyPct: 26, bendY: -6 },
    { side: 'left', xPct: 16, yPct: 62, txPct: 48, tyPct: 42, bendY: 4 },
    { side: 'right', xPct: 84, yPct: 50, txPct: 57, tyPct: 36, bendY: 6 },
    { side: 'left', xPct: 18, yPct: 14, txPct: 58, tyPct: 32, bendY: -4 },
    { side: 'right', xPct: 82, yPct: 68, txPct: 46, tyPct: 50, bendY: 8 },
  ],
  'chrome-ribbon': [
    { side: 'left', xPct: 16, yPct: 26, txPct: 36, tyPct: 50, bendY: 10 },
    { side: 'right', xPct: 84, yPct: 18, txPct: 68, tyPct: 26, bendY: -6 },
    { side: 'left', xPct: 16, yPct: 62, txPct: 48, tyPct: 42, bendY: 4 },
    { side: 'right', xPct: 84, yPct: 50, txPct: 57, tyPct: 36, bendY: 6 },
    { side: 'left', xPct: 18, yPct: 14, txPct: 58, tyPct: 32, bendY: -4 },
    { side: 'right', xPct: 82, yPct: 68, txPct: 46, tyPct: 50, bendY: 8 },
  ],
  'prism-ribbon': [
    { side: 'left', xPct: 16, yPct: 26, txPct: 36, tyPct: 50, bendY: 10 },
    { side: 'right', xPct: 84, yPct: 18, txPct: 68, tyPct: 26, bendY: -6 },
    { side: 'left', xPct: 16, yPct: 62, txPct: 48, tyPct: 42, bendY: 4 },
    { side: 'right', xPct: 84, yPct: 50, txPct: 57, tyPct: 36, bendY: 6 },
    { side: 'left', xPct: 18, yPct: 14, txPct: 58, tyPct: 32, bendY: -4 },
    { side: 'right', xPct: 82, yPct: 68, txPct: 46, tyPct: 50, bendY: 8 },
  ],
  // Mode 3: Trefoil Knot — feeds directly into the 3 glass lobes
  'trefoil-knot': [
    { side: 'left', xPct: 15, yPct: 24, txPct: 44, tyPct: 32, bendY: 3 },
    { side: 'right', xPct: 85, yPct: 26, txPct: 56, tyPct: 33, bendY: 3 },
    { side: 'left', xPct: 15, yPct: 52, txPct: 41, tyPct: 46, bendY: 4 },
    { side: 'right', xPct: 85, yPct: 54, txPct: 59, tyPct: 45, bendY: 4 },
    { side: 'left', xPct: 18, yPct: 10, txPct: 49, tyPct: 24, bendY: 2 },
    { side: 'right', xPct: 82, yPct: 12, txPct: 52, tyPct: 25, bendY: 2 },
  ],
  // Mode 4: Concentric Orbital Rings — tangent streams onto outer/mid/inner rings
  'orbital-rings': [
    { side: 'left', xPct: 15, yPct: 22, txPct: 37, tyPct: 34, bendY: -6 },
    { side: 'right', xPct: 85, yPct: 22, txPct: 63, tyPct: 34, bendY: -6 },
    { side: 'left', xPct: 14, yPct: 48, txPct: 33, tyPct: 42, bendY: 6 },
    { side: 'right', xPct: 86, yPct: 48, txPct: 67, tyPct: 42, bendY: 6 },
    { side: 'left', xPct: 19, yPct: 66, txPct: 43, tyPct: 50, bendY: 8 },
    { side: 'right', xPct: 81, yPct: 66, txPct: 57, tyPct: 50, bendY: 8 },
  ],
  // Mode 5: Glass Horizon Wave — flows smoothly into the horizontal wave crest
  'aurora-horizon': [
    { side: 'left', xPct: 15, yPct: 18, txPct: 28, tyPct: 42, bendY: 6 },
    { side: 'right', xPct: 85, yPct: 18, txPct: 72, tyPct: 42, bendY: 6 },
    { side: 'left', xPct: 16, yPct: 64, txPct: 38, tyPct: 44, bendY: -6 },
    { side: 'right', xPct: 84, yPct: 64, txPct: 62, tyPct: 44, bendY: -6 },
    { side: 'left', xPct: 20, yPct: 8, txPct: 46, tyPct: 40, bendY: 8 },
    { side: 'right', xPct: 80, yPct: 8, txPct: 54, tyPct: 40, bendY: 8 },
  ],
  // Mode 6: Liquid Lens — radial light threads converging on lens rim
  'liquid-lens': [
    { side: 'left', xPct: 15, yPct: 24, txPct: 37, tyPct: 34, bendY: -3 },
    { side: 'right', xPct: 85, yPct: 24, txPct: 63, tyPct: 34, bendY: -3 },
    { side: 'left', xPct: 14, yPct: 52, txPct: 36, tyPct: 44, bendY: 3 },
    { side: 'right', xPct: 86, yPct: 52, txPct: 64, tyPct: 44, bendY: 3 },
    { side: 'left', xPct: 19, yPct: 10, txPct: 44, tyPct: 26, bendY: -2 },
    { side: 'right', xPct: 81, yPct: 10, txPct: 56, tyPct: 26, bendY: -2 },
  ],
  // Mode 7: Mobius Glass — curves along the twisted glass loop
  'mobius-glass': [
    { side: 'left', xPct: 15, yPct: 22, txPct: 39, tyPct: 34, bendY: 4 },
    { side: 'right', xPct: 85, yPct: 24, txPct: 62, tyPct: 35, bendY: -4 },
    { side: 'left', xPct: 15, yPct: 54, txPct: 38, tyPct: 46, bendY: -4 },
    { side: 'right', xPct: 85, yPct: 52, txPct: 61, tyPct: 45, bendY: 4 },
    { side: 'left', xPct: 18, yPct: 10, txPct: 48, tyPct: 26, bendY: 2 },
    { side: 'right', xPct: 82, yPct: 68, txPct: 51, tyPct: 52, bendY: 5 },
  ],
  // Mode 8: Traffic Aurora — streams ride directly into the 3 concentric arcs
  'traffic-aurora': [
    { side: 'left', xPct: 14, yPct: 18, txPct: 29, tyPct: 30, bendY: -5 },
    { side: 'right', xPct: 86, yPct: 18, txPct: 71, tyPct: 30, bendY: -5 },
    { side: 'left', xPct: 14, yPct: 40, txPct: 36, tyPct: 41, bendY: -3 },
    { side: 'right', xPct: 86, yPct: 40, txPct: 64, tyPct: 41, bendY: -3 },
    { side: 'left', xPct: 16, yPct: 62, txPct: 43, tyPct: 50, bendY: 2 },
    { side: 'right', xPct: 84, yPct: 62, txPct: 57, tyPct: 50, bendY: 2 },
  ],
  // Clean mode: converges gently toward upper center above the Connect Orb
  none: [
    { side: 'left', xPct: 16, yPct: 30, txPct: 48, tyPct: 74, bendY: 12 },
    { side: 'right', xPct: 84, yPct: 30, txPct: 52, tyPct: 74, bendY: 12 },
    { side: 'left', xPct: 16, yPct: 52, txPct: 46, tyPct: 78, bendY: 8 },
    { side: 'right', xPct: 84, yPct: 52, txPct: 54, tyPct: 78, bendY: 8 },
    { side: 'left', xPct: 20, yPct: 14, txPct: 49, tyPct: 70, bendY: 14 },
    { side: 'right', xPct: 80, yPct: 14, txPct: 51, tyPct: 70, bendY: 14 },
  ],
};

export interface ConnectedAppsFlowOverlayProps {
  onOpenFlow?: () => void;
}

export function ConnectedAppsFlowOverlay({
  onOpenFlow,
}: ConnectedAppsFlowOverlayProps) {
  const {
    connections,
    status,
    windowMode,
    normalizedTrafficIntensity,
    setWindowMode,
    setActiveTab,
  } = useAether();
  const { settings: themeSettings } = useTheme();
  const prefersReducedMotion = Boolean(useReducedMotion());

  const slots = MODE_SLOTS[themeSettings.heroVisual] ?? MODE_SLOTS['glass-ribbon'];

  const apps = useMemo<FlowAppItem[]>(() => {
    if (status?.connectionState !== 'connected' || connections.length === 0) {
      return [];
    }

    const grouped = new Map<
      string,
      { label: string; bytes: number; count: number; kinds: Record<FlowKind, number> }
    >();

    for (const conn of connections) {
      const sourceRaw = conn.processName?.trim() || extractHost(conn.destination);
      const key = sourceRaw.toLowerCase();
      const kind = classifyOutbound(conn.outbound);
      const bytes = Math.max(0, conn.uploadBytes) + Math.max(0, conn.downloadBytes);
      const existing = grouped.get(key);
      if (existing) {
        existing.bytes += bytes;
        existing.count += 1;
        existing.kinds[kind] += 1;
      } else {
        grouped.set(key, {
          label: cleanAppLabel(sourceRaw),
          bytes,
          count: 1,
          kinds: {
            proxy: kind === 'proxy' ? 1 : 0,
            direct: kind === 'direct' ? 1 : 0,
            block: kind === 'block' ? 1 : 0,
          },
        });
      }
    }

    return Array.from(grouped.entries())
      .map(([key, item]) => {
        const dominant: FlowKind =
          item.kinds.proxy >= item.kinds.direct && item.kinds.proxy >= item.kinds.block
            ? 'proxy'
            : item.kinds.direct >= item.kinds.block
              ? 'direct'
              : 'block';
        return {
          key,
          label: item.label,
          kind: dominant,
          bytes: item.bytes,
          count: item.count,
        };
      })
      .sort((a, b) => b.bytes - a.bytes || b.count - a.count)
      .slice(0, slots.length);
  }, [connections, slots.length, status?.connectionState]);

  if (apps.length === 0) return null;

  const durationSec = Math.max(0.85, 2.35 - normalizedTrafficIntensity * 1.35);

  const handlePillClick = () => {
    if (onOpenFlow) {
      onOpenFlow();
      return;
    }
    setActiveTab('routing');
    if (windowMode === 'compact') {
      setWindowMode('pro');
    }
  };

  return (
    <div
      aria-label="Active connected apps"
      className="pointer-events-none absolute inset-x-0 top-[44px] bottom-[210px] z-[5] overflow-hidden"
    >
      <svg
        viewBox="0 0 100 100"
        preserveAspectRatio="none"
        aria-hidden="true"
        className="h-full w-full"
      >
        <defs>
          <filter id="aetherFlowGlow" x="-20%" y="-20%" width="140%" height="140%">
            <feGaussianBlur stdDeviation="0.55" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        {apps.map((app, index) => {
          const slot = slots[index];
          const color = FLOW_COLOR[app.kind];
          const bend = slot.bendY ?? 0;
          const c1x = slot.side === 'left' ? slot.xPct + 14 : slot.xPct - 14;
          const c2x = slot.side === 'left' ? slot.txPct - 8 : slot.txPct + 8;
          const c1y = slot.yPct + bend;
          const c2y = slot.tyPct - bend * 0.4;
          const d = `M ${slot.xPct} ${slot.yPct} C ${c1x} ${c1y}, ${c2x} ${c2y}, ${slot.txPct} ${slot.tyPct}`;
          return (
            <g key={`path-${app.key}-${themeSettings.heroVisual}`}>
              <path
                d={d}
                fill="none"
                stroke={color}
                strokeOpacity={0.14}
                strokeWidth={0.35}
                vectorEffect="non-scaling-stroke"
              />
              <path
                d={d}
                fill="none"
                stroke={color}
                strokeOpacity={0.78}
                strokeWidth={1.0}
                strokeLinecap="round"
                vectorEffect="non-scaling-stroke"
                filter="url(#aetherFlowGlow)"
                className="aether-flow-pulse"
                style={{
                  animationDuration: `${durationSec}s`,
                  animationDelay: `${index * -0.37}s`,
                }}
              />
              <circle
                cx={slot.txPct}
                cy={slot.tyPct}
                r={0.85}
                fill={color}
                fillOpacity={0.62}
              />
            </g>
          );
        })}
      </svg>

      <AnimatePresence initial={false}>
        {apps.map((app, index) => {
          const slot = slots[index];
          const color = FLOW_COLOR[app.kind];
          const isLeft = slot.side === 'left';
          return (
            <motion.button
              key={app.key}
              type="button"
              onClick={handlePillClick}
              initial={
                prefersReducedMotion
                  ? { opacity: 0 }
                  : { opacity: 0, x: isLeft ? -8 : 8, scale: 0.94 }
              }
              animate={{
                opacity: 1,
                x: 0,
                scale: 1,
                top: `${slot.yPct}%`,
              }}
              exit={
                prefersReducedMotion
                  ? { opacity: 0 }
                  : { opacity: 0, x: isLeft ? -6 : 6, scale: 0.94 }
              }
              transition={{ duration: 0.34, ease: AETHER_EASE_VELVET }}
              style={{
                left: isLeft ? '14px' : undefined,
                right: isLeft ? undefined : '14px',
                transform: 'translateY(-50%)',
              }}
              title={`${app.label} · ${app.count} · ${app.kind.toUpperCase()}`}
              className="pointer-events-auto absolute flex h-[24px] max-w-[116px] items-center gap-1.5 rounded-full border border-white/[0.10] bg-[#0B0B10]/72 px-2.5 text-[10.5px] font-normal tracking-[0.01em] text-[#E8E8EE] shadow-[0_6px_22px_rgba(0,0,0,0.42)] backdrop-blur-md transition-colors hover:border-white/[0.26] hover:bg-[#12121A]/88"
            >
              <span
                aria-hidden="true"
                className="h-[5px] w-[5px] shrink-0 rounded-full"
                style={{
                  backgroundColor: color,
                  boxShadow: `0 0 6px ${color}`,
                }}
              />
              <span className="truncate">{app.label}</span>
            </motion.button>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
